/// Mostra um erro fatal ao usuário. No Windows (sem console no release) abre uma caixa de diálogo.
pub fn show_fatal_error(msg: &str) {
    log::error!("{msg}");
    eprintln!("Marble Marcher: {msg}");

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |s: &str| {
            s.encode_utf16()
                .chain(std::iter::once(0))
                .collect::<Vec<u16>>()
        };
        let text = wide(msg);
        let title = wide("Marble Marcher");
        // SAFETY: ponteiros válidos para strings UTF-16 terminadas em zero durante a chamada.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}
