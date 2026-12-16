//! TFM2 Classic UI: gerenciamento no estilo do Teamfight Manager 1.
//!
//! Primeira versão de teste: barra de botões embaixo que abre o menu do próprio
//! jogo (movido, não recriado, para os cliques continuarem navegando).
//! Teclas: O liga/desliga, P grava o estado no log.
//!
//! NÃO criar a casa (`gaming_house_bg`) fora da aba Gaming House: o jogo dá panic
//! (data.rs, unwrap em None) e fecha. A casa é a própria aba.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use mod_api_stable::{declare_stable_mod, ClientSceneKindV1, StableClient, StableExtension, StableHost, StableMod};

const MOD_ID: &str = "tfm2_classic_ui";

const SIDEBAR: &str = "main.top.left";
const BAR: &str = "main.classic_bar";
const CONTENT: &str = "main.top.right";
const HOUSE: &str = "main.top.right.gaming_house_bg";

const SCREEN_W: u32 = 1920;
const SCREEN_H: u32 = 1080;
const BAR_H: u32 = 48;
const CONTENT_W: u32 = 1656;
/// x absoluto do conteúdo, centralizado.
const CONTENT_X: f32 = ((SCREEN_W - CONTENT_W) / 2) as f32;
/// Conteúdo mais alto que o original (56) para a barra não cobrir o rodapé das telas.
const CONTENT_Y: u32 = 40;
const CONTENT_Y_GAME: u32 = 56;
/// Botões da barra e menu lateral.
const BUTTON_X: u32 = 28;
const BUTTON_W: u32 = 360;
const BUTTON_GAP: u32 = 16;
const SIDEBAR_W: u32 = 264;

/// Filhos do menu lateral (vistos na sonda, jogo 0.8.0).
const ITEMS: &[&str] = &[
    "team_header", "search", "search_gap", "group_today", "home", "news_category", "group_team",
    "team_category", "house_category", "group_competition", "schedule_category", "group_market",
    "recruit_category", "group_club", "info_category", "group_data", "etc_category",
];

/// (chave do botão em text/ui.i18n, itens do menu lateral que ele mostra, altura do painel)
const GROUPS: &[(&str, &[&str], u32)] = &[
    ("team", &["team_category", "house_category"], 210),
    ("management", &["recruit_category", "info_category"], 294),
    ("competition", &["schedule_category"], 88),
    ("game", &["home", "news_category"], 126),
    ("system", &["search", "etc_category"], 170),
];

/// Grupo aberto: 0 = nenhum, n = GROUPS[n - 1].
static MENU: AtomicUsize = AtomicUsize::new(0);
/// Botão clicado neste frame. O handler só grava aqui: se a barra for recriada e o
/// mesmo clique tiver dois handlers, o menu ainda alterna uma vez só.
static CLICKED: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct State {
    off: bool,
    keys_down: [bool; 2],
    tab: Option<String>,
    menu: usize,
    /// `x` aplicado ao conteúdo (deslocamento sobre a posição que o layout daria).
    content_x: f32,
    /// Frames desde a última mudança; o log sai quando o layout já assentou.
    since_change: u32,
}

#[derive(Default)]
struct Client {
    st: Mutex<State>,
}

fn log_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("TFM2ClassicUI").join("mod.log"))
}

fn log(msg: &str) {
    let Some(path) = log_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{msg}");
    }
}

fn spawn_bar(ctx: &mut StableClient<'_>) {
    let mut src = format!(
        "classic_bar:color {{ width: 1920px; height: {BAR_H}px; anchor_y: 1; pivot_y: 1; color: #fffffeff; \
         child_type: LeftToRight {{ spacing: {BUTTON_GAP}px; }}"
    );
    for (i, (key, _, _)) in GROUPS.iter().enumerate() {
        let x = if i == 0 { BUTTON_X } else { 0 };
        let _ = write!(
            src,
            " #b{i}:color_icon_button {{ @\"asset/base/style/main#tertiary_button\"; x: {x}px; y: 4px; \
             width: {BUTTON_W}px; height: 40px; text: {{ text: \"#asset/{MOD_ID}/text/ui?bar.{key}\"; \
             font: \"asset/base/font/set/bold\"; size: 18; align_x: Center; align_y: Center; }} }}"
        );
    }
    src.push_str(" }");
    let spawned = ctx.ui_spawn_source("main", &src);
    log(&format!("barra criada: {spawned}"));
    for i in 0..GROUPS.len() {
        let ok = ctx.ui_register_click(&format!("{BAR}.b{i}"), "", move |_| {
            CLICKED.store(i + 1, Ordering::Relaxed);
        });
        if !ok {
            log(&format!("clique não registrado: b{i}"));
        }
    }
}

/// `z` não passa para os filhos: sem isto o fundo do painel cobre os próprios botões.
fn set_z(ctx: &mut StableClient<'_>, path: &str, z: u32) {
    ctx.ui_set_properties(path, &format!("z: {z};"));
    let child_z = if z == 0 { 0 } else { z + 1 };
    for child in ctx.ui_child_names(path) {
        set_z(ctx, &format!("{path}.{child}"), child_z);
    }
}

fn set_visible(ctx: &mut StableClient<'_>, path: &str, visible: bool) {
    if ctx.ui_visible(path) == Some(!visible) {
        ctx.ui_set_visible(path, visible);
    }
}

fn show_menu(ctx: &mut StableClient<'_>, menu: usize, changed: bool) {
    let group = menu.checked_sub(1).and_then(|i| GROUPS.get(i));
    set_visible(ctx, SIDEBAR, group.is_some());
    let Some((_, shown, height)) = group else { return };
    for item in ITEMS {
        set_visible(ctx, &format!("{SIDEBAR}.{item}"), shown.contains(item));
    }
    if changed {
        // Centralizado sobre o botão que o abriu; z para ficar acima do conteúdo.
        let x = BUTTON_X + (menu as u32 - 1) * (BUTTON_W + BUTTON_GAP) + (BUTTON_W - SIDEBAR_W) / 2;
        let y = SCREEN_H - BAR_H - height;
        let ok = ctx.ui_set_properties(SIDEBAR, &format!("x: {x}px; y: {y}px; height: {height}px;"));
        set_z(ctx, SIDEBAR, 200);
        log(&format!("painel x={x} y={y} h={height}: {ok}"));
    }
}

/// Mantém o conteúdo centralizado com o painel aberto ou fechado. Corrige pelo
/// retângulo medido, sem depender de como o layout soma o `x` do menu.
fn place_content(ctx: &mut StableClient<'_>, content_x: &mut f32) {
    if let Some((x, ..)) = ctx.ui_node_rect(CONTENT) {
        if (x - CONTENT_X).abs() > 0.5 {
            *content_x += CONTENT_X - x;
        }
    }
    ctx.ui_set_properties(CONTENT, &format!("x: {content_x}px; y: {CONTENT_Y}px;"));
}

/// Devolve o menu lateral ao estado original do jogo.
fn restore(ctx: &mut StableClient<'_>) {
    ctx.ui_remove_node(BAR);
    ctx.ui_set_properties(CONTENT, &format!("x: 0px; y: {CONTENT_Y_GAME}px;"));
    ctx.ui_set_properties(SIDEBAR, "x: 0px; y: 0px; height: 1080px;");
    set_z(ctx, SIDEBAR, 0);
    set_visible(ctx, SIDEBAR, true);
    for item in ITEMS {
        set_visible(ctx, &format!("{SIDEBAR}.{item}"), true);
    }
}

fn dump(ctx: &mut StableClient<'_>, why: &str) {
    let mut s = format!("---- {why} | aba={:?}\n", ctx.client_main_tab());
    let mut paths: Vec<String> = ["main", "main.top", SIDEBAR, CONTENT, "main.bottom", BAR]
        .map(String::from)
        .to_vec();
    paths.extend(ITEMS.iter().map(|i| format!("{SIDEBAR}.{i}")));
    paths.extend((0..GROUPS.len()).map(|i| format!("{BAR}.b{i}")));
    paths.extend(ctx.ui_child_names(CONTENT).iter().map(|c| format!("{CONTENT}.{c}")));
    for p in &paths {
        let _ = writeln!(s, "{p} vis={:?} rect={:?}", ctx.ui_visible(p), ctx.ui_node_rect(p));
    }
    if ctx.ui_exists(HOUSE) {
        let _ = writeln!(s, "{HOUSE} runner={:?}", ctx.ui_runner_name(HOUSE));
    }
    log(&s);
}

impl StableExtension for Client {
    fn on_init(&self, _ctx: &mut StableClient<'_>) {
        if let Some(p) = log_path() {
            let _ = fs::rename(&p, p.with_extension("prev.log"));
        }
        log("init");
    }

    fn post_update(&self, ctx: &mut StableClient<'_>, _dt_micros: u64) {
        let mut st = match self.st.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        if !ctx.is_in_game()
            || ctx.client_scene_kind() != Some(ClientSceneKindV1::Main)
            || !ctx.ui_exists(SIDEBAR)
        {
            MENU.store(0, Ordering::Relaxed);
            return;
        }

        let mut pressed = [false; 2];
        for (i, key) in ["O", "P"].iter().enumerate() {
            let down = ctx.key_pressed(key);
            pressed[i] = down && !st.keys_down[i];
            st.keys_down[i] = down;
        }
        let [toggle, probe] = pressed;

        let tab = ctx.client_main_tab();
        if tab != st.tab {
            log(&format!("aba {:?} -> {:?}", st.tab, tab));
            st.tab = tab;
            st.since_change = 0;
            MENU.store(0, Ordering::Relaxed);
        }
        if toggle {
            st.off = !st.off;
            st.since_change = 0;
            log(&format!("modo clássico: {}", !st.off));
            if st.off {
                MENU.store(0, Ordering::Relaxed);
                st.menu = 0;
                restore(ctx);
                st.content_x = 0.0;
            }
        }
        if probe {
            dump(ctx, "tecla P");
        }

        if !st.off {
            if !ctx.ui_exists(BAR) {
                spawn_bar(ctx);
                st.since_change = 0;
            }
            let clicked = CLICKED.swap(0, Ordering::Relaxed);
            if clicked != 0 {
                let open = MENU.load(Ordering::Relaxed);
                MENU.store(if open == clicked { 0 } else { clicked }, Ordering::Relaxed);
            }
            let menu = MENU.load(Ordering::Relaxed);
            if menu != st.menu {
                st.menu = menu;
                st.since_change = 0;
            }
            // Também no frame seguinte a uma troca de aba: o jogo recria o conteúdo.
            let changed = st.since_change <= 1;
            show_menu(ctx, menu, changed);
            // Espaçados: o retângulo só reflete a mudança depois do layout.
            if matches!(st.since_change, 3 | 10 | 30) {
                place_content(ctx, &mut st.content_x);
            }
        }

        st.since_change = st.since_change.saturating_add(1);
        if st.since_change == 60 {
            let why = format!("menu={} off={}", st.menu, st.off);
            dump(ctx, &why);
        }
    }
}

fn init(_host: &StableHost) -> StableMod {
    let mut decl = StableMod::new(MOD_ID);
    decl.set_extension(Client::default());
    decl
}

declare_stable_mod!(init);
