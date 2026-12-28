use std::path::PathBuf;

use windows::{
    core::HRESULT,
    Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::{CoCreateInstance, CLSCTX_ALL},
        UI::Shell::*,
    },
};

use crate::{shell, Result};

const COPYENGINE_E_USER_CANCELLED: HRESULT = HRESULT(0x8027_0000_u32 as i32);

/// Moves `items` to the Recycle Bin as a single operation, so one Ctrl+Z in
/// Explorer brings all of them back.
///
/// Explorer's own dialogs handle the awkward cases: files in use, items that
/// need administrator rights, and anything too large for the bin, which is
/// only deleted for good if the user agrees.
pub fn recycle(items: &[PathBuf]) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let flags = FOF_ALLOWUNDO
        | FOF_NOCONFIRMATION
        | FOF_WANTNUKEWARNING
        | FOFX_ADDUNDORECORD
        | FOFX_RECYCLEONDELETE
        | FOFX_SHOWELEVATIONPROMPT;
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        operation.SetOperationFlags(flags)?;
        operation.DeleteItems(&shell::array(items)?)?;
        match operation.PerformOperations() {
            Err(error) if cancelled(error.code()) => Ok(()),
            outcome => Ok(outcome?),
        }
    }
}

fn cancelled(code: HRESULT) -> bool {
    code == COPYENGINE_E_USER_CANCELLED || code == ERROR_CANCELLED.to_hresult()
}
