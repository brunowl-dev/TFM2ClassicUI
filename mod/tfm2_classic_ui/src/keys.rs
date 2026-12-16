//! Aperta um atalho do jogo pelo Windows (a API do mod não troca de aba).

/// Nome mostrado no menu do jogo ("F2", "J", "Home") -> código de tecla virtual.
pub fn virtual_key(name: &str) -> Option<u8> {
    if name == "Home" {
        return Some(0x24);
    }
    if let &[c] = name.as_bytes() {
        return c.is_ascii_uppercase().then_some(c);
    }
    let n: u8 = name.strip_prefix('F')?.parse().ok()?;
    (1..=12).contains(&n).then(|| 0x6F + n)
}

#[cfg(windows)]
mod os {
    #[link(name = "user32")]
    extern "system" {
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        fn MapVirtualKeyW(code: u32, map_type: u32) -> u32;
        fn GetForegroundWindow() -> *mut core::ffi::c_void;
        fn GetWindowThreadProcessId(window: *mut core::ffi::c_void, pid: *mut u32) -> u32;
    }

    pub fn game_focused() -> bool {
        let mut pid = 0;
        // SAFETY: chamadas do Win32 sem pré-condições; `pid` é um u32 válido.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
        pid == std::process::id()
    }

    /// Só com o jogo em foco, para nunca digitar em outro programa.
    pub fn tap(vk: u8) -> bool {
        if !game_focused() {
            return false;
        }
        // Home é tecla estendida: sem a flag o jogo leria a do teclado numérico.
        let extended = u32::from(vk == 0x24);
        // SAFETY: apenas enfileira um evento de tecla (aperta e solta).
        unsafe {
            let scan = MapVirtualKeyW(vk.into(), 0) as u8;
            keybd_event(vk, scan, extended, 0);
            keybd_event(vk, scan, extended | 2, 0);
        }
        true
    }
}

#[cfg(not(windows))]
mod os {
    pub fn game_focused() -> bool {
        false
    }
    pub fn tap(_vk: u8) -> bool {
        false
    }
}

pub use os::{game_focused, tap};

#[cfg(test)]
mod tests {
    use super::virtual_key;

    #[test]
    fn nomes_do_menu_viram_teclas() {
        assert_eq!(virtual_key("F1"), Some(0x70));
        assert_eq!(virtual_key("F12"), Some(0x7B));
        assert_eq!(virtual_key("J"), Some(0x4A));
        assert_eq!(virtual_key("F"), Some(0x46));
        assert_eq!(virtual_key("Home"), Some(0x24));
        for bad in ["", "F13", "F0", "j", "Space"] {
            assert_eq!(virtual_key(bad), None, "{bad}");
        }
    }
}
