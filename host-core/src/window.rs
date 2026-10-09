//! Fenêtre de l'hôte vue du système (Windows) : la réduire pendant une session, la rétablir ensuite.

/// Titre de la fenêtre de l'hôte : celui de la page de l'agent (agent/ui/index.html) et de la fenêtre de l'application de bureau.
#[cfg_attr(not(windows), allow(dead_code))]
const WINDOW_TITLE: &str = "ARIA Remote";

/// Réduit la fenêtre de l'agent pendant une session (elle ne gêne plus l'écran partagé), la rétablit sans lui voler le focus à la fin.
/// Réduite, pas masquée : elle reste dans la barre des tâches, d'où la personne devant l'appareil peut couper la session. Sans effet hors Windows.
pub fn minimize_window(minimize: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsIconic, IsWindowVisible, ShowWindow, SW_MINIMIZE, SW_SHOWNOACTIVATE};

        unsafe extern "system" fn visit(hwnd: HWND, minimize: LPARAM) -> BOOL {
            let mut title = [0u16; 64];
            let len = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
            // Fenêtre d'application Edge/Chrome : son titre est celui de la page (ui/index.html). Une fenêtre réduite reste « visible » pour Windows : on teste IsIconic.
            if String::from_utf16_lossy(&title[..len]) == WINDOW_TITLE && IsWindowVisible(hwnd) != 0 && (minimize != 0) != (IsIconic(hwnd) != 0) {
                ShowWindow(hwnd, if minimize != 0 { SW_MINIMIZE } else { SW_SHOWNOACTIVATE });
            }
            1
        }
        unsafe { EnumWindows(Some(visit), LPARAM::from(minimize)); }
    }
    #[cfg(not(windows))]
    let _ = minimize;
}
