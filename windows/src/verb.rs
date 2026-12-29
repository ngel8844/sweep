//! The right-click entries, served to Explorer from this exe.
//!
//! Explorer starts the exe through COM and hands over the whole selection in
//! one call. Nothing is loaded into Explorer itself, and any number of
//! selected items becomes a single sweep.

use std::{cell::RefCell, ffi::c_void, path::PathBuf, rc::Rc};

use windows::{
    core::{implement, IUnknown, Interface, Result, GUID, PCWSTR},
    Win32::{
        Foundation::{BOOL, CLASS_E_NOAGGREGATION, E_NOTIMPL, HWND, POINT},
        System::Com::{
            CoRegisterClassObject, CoRevokeClassObject, IClassFactory, IClassFactory_Impl,
            CLSCTX_LOCAL_SERVER, REGCLS_SINGLEUSE,
        },
        UI::{
            Shell::{
                IExecuteCommand, IExecuteCommand_Impl, IObjectWithSelection,
                IObjectWithSelection_Impl, IShellItemArray,
            },
            WindowsAndMessaging::{
                DispatchMessageW, GetMessageW, KillTimer, PostQuitMessage, SetTimer, MSG, WM_TIMER,
            },
        },
    },
};

use crate::shell;

/// What Sweep adds to the right-click menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// Empty the selected folders.
    Contents,
    /// Take the extra copies of identical files out of the selection.
    Duplicates,
}

impl Verb {
    /// The COM class Explorer starts when this entry is chosen.
    pub const fn class(self) -> GUID {
        GUID::from_u128(match self {
            Self::Contents => 0x0292EE93_9756_4A1D_A332_C58B53E6B39A,
            Self::Duplicates => 0xF98D4415_1C6D_455E_B0AF_672B51E28356,
        })
    }
}

/// How long to wait for Explorer before giving up and exiting.
const PATIENCE_MS: u32 = 30_000;

type Selection = Rc<RefCell<Vec<PathBuf>>>;

/// Waits for Explorer to invoke `verb` and returns what was selected.
pub fn serve(verb: Verb) -> Result<Vec<PathBuf>> {
    let chosen = Selection::default();
    let factory: IClassFactory = Factory(chosen.clone()).into();
    unsafe {
        let registration = CoRegisterClassObject(
            &verb.class(),
            &factory,
            CLSCTX_LOCAL_SERVER,
            REGCLS_SINGLEUSE,
        )?;
        let timer = SetTimer(HWND::default(), 0, PATIENCE_MS, None);

        let mut message = MSG::default();
        while GetMessageW(&mut message, HWND::default(), 0, 0).as_bool()
            && message.message != WM_TIMER
        {
            DispatchMessageW(&message);
        }

        let _ = KillTimer(HWND::default(), timer);
        CoRevokeClassObject(registration)?;
    }
    Ok(chosen.take())
}

#[implement(IClassFactory)]
struct Factory(Selection);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Option<&IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let command: IExecuteCommand = Command {
            pending: RefCell::default(),
            chosen: self.0.clone(),
        }
        .into();
        unsafe { command.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

#[implement(IExecuteCommand, IObjectWithSelection)]
struct Command {
    pending: RefCell<Vec<PathBuf>>,
    chosen: Selection,
}

impl IObjectWithSelection_Impl for Command_Impl {
    fn SetSelection(&self, items: Option<&IShellItemArray>) -> Result<()> {
        *self.pending.borrow_mut() = items.map(shell::paths).transpose()?.unwrap_or_default();
        Ok(())
    }

    fn GetSelection(&self, _iid: *const GUID, _object: *mut *mut c_void) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

impl IExecuteCommand_Impl for Command_Impl {
    /// Returns to Explorer straight away; the sweep runs once the message
    /// loop in `serve` has unwound.
    fn Execute(&self) -> Result<()> {
        self.chosen.replace(self.pending.take());
        unsafe { PostQuitMessage(0) };
        Ok(())
    }

    fn SetKeyState(&self, _keys: u32) -> Result<()> {
        Ok(())
    }

    fn SetParameters(&self, _parameters: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn SetPosition(&self, _point: &POINT) -> Result<()> {
        Ok(())
    }

    fn SetShowWindow(&self, _show: i32) -> Result<()> {
        Ok(())
    }

    fn SetNoShowUI(&self, _quiet: BOOL) -> Result<()> {
        Ok(())
    }

    fn SetDirectory(&self, _directory: &PCWSTR) -> Result<()> {
        Ok(())
    }
}
