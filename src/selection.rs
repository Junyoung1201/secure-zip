// Explorer invokes this one-shot local COM server for the whole selection.
// No shell extension is loaded into Explorer, and no path list is serialized
// onto a command line. Leave COM before displaying UI or reading file data.
use anyhow::{Context, Result, ensure};
use std::{
    ffi::c_void,
    sync::mpsc::{self, Sender},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{CLASS_E_NOAGGREGATION, POINTL},
    System::{
        Com::{
            CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoInitializeEx, CoRegisterClassObject,
            CoRevokeClassObject, CoTaskMemFree, CoUninitialize, IClassFactory, IClassFactory_Impl,
            IDataObject, REGCLS_SINGLEUSE,
        },
        Ole::{DROPEFFECT, DROPEFFECT_COPY, IDropTarget, IDropTarget_Impl},
        SystemServices::MODIFIERKEYS_FLAGS,
    },
    UI::{
        Shell::{IShellItemArray, SHCreateShellItemArrayFromDataObject, SIGDN_FILESYSPATH},
        WindowsAndMessaging::{DispatchMessageW, GetMessageW, KillTimer, MSG, SetTimer},
    },
};
use windows_core::{BOOL, GUID, IUnknown, Interface, Ref, Result as ComResult, implement};

// Must match both Windows installers.
const CLASS: GUID = GUID::from_u128(0x571219d4_88bb_44b5_ab77_b343cccb439e);
type Selection = Result<Vec<String>>;

#[implement(IClassFactory)]
struct Factory(Sender<Selection>);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> ComResult<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let target: IDropTarget = Target(self.0.clone()).into();
        unsafe { target.query(iid, out).ok() }
    }

    fn LockServer(&self, _: BOOL) -> ComResult<()> {
        Ok(())
    }
}

#[implement(IDropTarget)]
struct Target(Sender<Selection>);

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        _: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> ComResult<()> {
        unsafe { *effect &= DROPEFFECT_COPY };
        Ok(())
    }
    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> ComResult<()> {
        unsafe { *effect &= DROPEFFECT_COPY };
        Ok(())
    }
    fn DragLeave(&self) -> ComResult<()> {
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> ComResult<()> {
        unsafe { *effect &= DROPEFFECT_COPY };
        let _ = self.0.send(paths(data));
        Ok(())
    }
}

fn paths(data: Ref<IDataObject>) -> Selection {
    unsafe {
        let items: IShellItemArray = SHCreateShellItemArrayFromDataObject(data.ok()?)?;
        let count = items.GetCount()? as usize;
        ensure!(
            (1..=crate::MAX_ENTRIES).contains(&count),
            "압축할 항목을 1~100,000개 선택하세요."
        );
        let mut paths = Vec::with_capacity(count);
        for index in 0..count {
            let item = items.GetItemAt(index as u32)?;
            let name = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .context("로컬 파일이나 폴더를 선택하세요.")?;
            let value = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            paths.push(value.context("파일 이름을 확인하세요.")?);
        }
        Ok(paths)
    }
}

pub fn receive() -> Selection {
    let (send, receive) = mpsc::channel();
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| {
            let factory: IClassFactory = Factory(send).into();
            let cookie =
                CoRegisterClassObject(&CLASS, &factory, CLSCTX_LOCAL_SERVER, REGCLS_SINGLEUSE)?;
            // Wake periodically even if Explorer abandons the activation.
            let timer = SetTimer(None, 0, 100, None);
            let started = Instant::now();
            let mut msg = MSG::default();
            let result = loop {
                if timer == 0
                    || started.elapsed() >= Duration::from_secs(60)
                    || GetMessageW(&mut msg, None, 0, 0).0 <= 0
                {
                    break Err(anyhow::anyhow!("탐색기에서 선택한 항목을 받지 못했습니다."));
                }
                DispatchMessageW(&msg);
                if let Ok(paths) = receive.try_recv() {
                    break paths;
                }
            };
            let _ = KillTimer(None, timer);
            let _ = CoRevokeClassObject(cookie);
            result
        })();
        CoUninitialize();
        result
    }
}
