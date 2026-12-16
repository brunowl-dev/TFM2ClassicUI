//! Teclado e mouse pelo Windows: a API do mod não troca de aba.

pub type Moved = ((i32, i32), (i32, i32), (i32, i32));

/// Posição na interface (1920x1080, centralizada) -> pixel dentro da janela.
pub fn to_client(x: f32, y: f32, width: i32, height: i32) -> (i32, i32) {
    let scale = (width as f32 / 1920.0).min(height as f32 / 1080.0);
    let left = (width as f32 - 1920.0 * scale) / 2.0;
    let top = (height as f32 - 1080.0 * scale) / 2.0;
    ((left + x * scale).round() as i32, (top + y * scale).round() as i32)
}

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
        fn GetClientRect(window: *mut core::ffi::c_void, rect: *mut [i32; 4]) -> i32;
        fn ClientToScreen(window: *mut core::ffi::c_void, point: *mut [i32; 2]) -> i32;
        fn GetCursorPos(point: *mut [i32; 2]) -> i32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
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

    /// Leva o cursor até um ponto da interface. Devolve (onde estava, alvo, tamanho
    /// da janela).
    pub fn move_cursor(x: f32, y: f32) -> Option<super::Moved> {
        if !game_focused() {
            return None;
        }
        let (mut rect, mut origin, mut old) = ([0; 4], [0; 2], [0; 2]);
        // SAFETY: os ponteiros são arrays locais com o layout de RECT e POINT.
        unsafe {
            let window = GetForegroundWindow();
            if GetClientRect(window, &mut rect) == 0 || ClientToScreen(window, &mut origin) == 0 {
                return None;
            }
            if GetCursorPos(&mut old) == 0 {
                return None;
            }
            let (cx, cy) = super::to_client(x, y, rect[2], rect[3]);
            let target = (origin[0] + cx, origin[1] + cy);
            SetCursorPos(target.0, target.1);
            Some(((old[0], old[1]), target, (rect[2], rect[3])))
        }
    }

    /// Um movimento de verdade, para o jogo atualizar o que está sob o cursor.
    pub fn nudge() {
        if game_focused() {
            // SAFETY: apenas enfileira um movimento relativo de 1 px.
            unsafe { mouse_event(1, 1, 0, 0, 0) };
        }
    }

    pub fn set_cursor((x, y): (i32, i32)) {
        // SAFETY: só reposiciona o cursor.
        unsafe { SetCursorPos(x, y) };
    }

    /// Botão esquerdo. Sem o jogo em foco só solta (nunca deixa preso).
    pub fn mouse_button(down: bool) {
        if down && !game_focused() {
            return;
        }
        // SAFETY: apenas enfileira um evento de mouse.
        unsafe { mouse_event(if down { 2 } else { 4 }, 0, 0, 0, 0) };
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
    pub fn move_cursor(_x: f32, _y: f32) -> Option<super::Moved> {
        None
    }
    pub fn nudge() {}
    pub fn set_cursor(_cursor: (i32, i32)) {}
    pub fn mouse_button(_down: bool) {}
}

pub use os::{game_focused, mouse_button, move_cursor, nudge, set_cursor, tap};

#[cfg(test)]
mod tests {
    use super::{to_client, virtual_key};

    #[test]
    fn interface_vira_pixel_da_janela() {
        assert_eq!(to_client(40.0, 540.0, 1920, 1080), (40, 540));
        assert_eq!(to_client(40.0, 540.0, 1280, 720), (27, 360));
        // Janela mais alta que 16:9: faixas em cima e embaixo.
        assert_eq!(to_client(0.0, 0.0, 1920, 1200), (0, 60));
    }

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
