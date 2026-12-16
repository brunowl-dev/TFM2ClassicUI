//! TFM2 Classic UI: gerenciamento no estilo do Teamfight Manager 1.
//!
//! Primeira versão de teste: barra de botões embaixo que abre o menu do próprio
//! jogo (movido, não recriado, para os cliques continuarem navegando).
//! Teclas: O liga/desliga, I põe a casa na aba atual, P grava o estado no log.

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
const HOUSE_PARENT: &str = "main.top.right";
const HOUSE_WRAP: &str = "main.top.right.classic_house";
const HOUSE_COPY: &str = "main.top.right.classic_house.gaming_house_bg";
const HOUSE_GAME: &str = "main.top.right.gaming_house_bg";
const HOUSE_ASSET: &str = "asset/base/ui/layout/gaming_house_bg";

const SCREEN_H: u32 = 1080;
const BAR_H: u32 = 72;

/// Filhos do menu lateral (vistos na sonda, jogo 0.8.0).
const ITEMS: &[&str] = &[
    "team_header", "search", "search_gap", "group_today", "home", "news_category", "group_team",
    "team_category", "house_category", "group_competition", "schedule_category", "group_market",
    "recruit_category", "group_club", "info_category", "group_data", "etc_category",
];

/// (botão da barra, itens do menu lateral que ele mostra, altura do painel)
const GROUPS: &[(&str, &[&str], u32)] = &[
    ("Team", &["team_category", "house_category"], 210),
    ("Management", &["recruit_category", "info_category"], 294),
    ("Competition", &["schedule_category"], 88),
    ("Game", &["home", "news_category"], 126),
    ("System", &["search", "etc_category"], 170),
];

/// Grupo aberto: 0 = nenhum, n = GROUPS[n - 1].
static MENU: AtomicUsize = AtomicUsize::new(0);
/// Botão clicado neste frame. O handler só grava aqui: se a barra for recriada e o
/// mesmo clique tiver dois handlers, o menu ainda alterna uma vez só.
static CLICKED: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct State {
    off: bool,
    house: bool,
    keys_down: [bool; 3],
    tab: Option<String>,
    menu: usize,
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
         child_type: LeftToRight {{ spacing: 16px; }}"
    );
    for (i, (name, _, _)) in GROUPS.iter().enumerate() {
        let x = if i == 0 { 28 } else { 0 };
        let _ = write!(
            src,
            " #b{i}:color_icon_button {{ @\"asset/base/style/main#tertiary_button\"; x: {x}px; y: 8px; \
             width: 360px; height: 56px; text: {{ text: \"{name}\"; font: \"asset/base/font/set/bold\"; \
             size: 24; align_x: Center; align_y: Center; }} }}"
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
        let y = SCREEN_H - BAR_H - height;
        let ok = ctx.ui_set_properties(SIDEBAR, &format!("y: {y}px; height: {height}px;"));
        log(&format!("painel y={y} h={height}: {ok}"));
    }
}

/// Devolve o menu lateral ao estado original do jogo.
fn restore(ctx: &mut StableClient<'_>) {
    ctx.ui_remove_node(BAR);
    ctx.ui_set_properties(SIDEBAR, "y: 0px; height: 1080px;");
    set_visible(ctx, SIDEBAR, true);
    for item in ITEMS {
        set_visible(ctx, &format!("{SIDEBAR}.{item}"), true);
    }
}

fn toggle_house(ctx: &mut StableClient<'_>, on: bool) {
    if !on {
        ctx.ui_remove_node(HOUSE_WRAP);
        return;
    }
    // Embrulho com id próprio: o nó do jogo na aba Gaming House tem o mesmo nome da casa.
    let wrap = ctx.ui_spawn_source(HOUSE_PARENT, "classic_house:empty { width: 100%; height: 100%; }");
    let house = ctx.ui_spawn_template(HOUSE_WRAP, HOUSE_ASSET, true);
    log(&format!("casa: embrulho={wrap} template={house}"));
}

fn dump(ctx: &mut StableClient<'_>, why: &str) {
    let mut s = format!("---- {why} | aba={:?}\n", ctx.client_main_tab());
    let mut paths: Vec<String> = ["main", "main.top", SIDEBAR, HOUSE_PARENT, "main.bottom", BAR]
        .map(String::from)
        .to_vec();
    paths.extend(ITEMS.iter().map(|i| format!("{SIDEBAR}.{i}")));
    paths.extend((0..GROUPS.len()).map(|i| format!("{BAR}.b{i}")));
    for parent in [HOUSE_PARENT, HOUSE_WRAP] {
        paths.extend(ctx.ui_child_names(parent).iter().map(|c| format!("{parent}.{c}")));
    }
    for p in &paths {
        let _ = writeln!(s, "{p} vis={:?} rect={:?}", ctx.ui_visible(p), ctx.ui_node_rect(p));
    }
    for house in [HOUSE_GAME, HOUSE_COPY] {
        if !ctx.ui_exists(house) {
            continue;
        }
        let _ = writeln!(s, "{house} runner={:?}", ctx.ui_runner_name(house));
        let _ = writeln!(s, "{house} state={:?}", ctx.ui_state_json(house));
        for c in ctx.ui_child_names(&format!("{house}.bg")) {
            let p = format!("{house}.bg.{c}");
            let _ = writeln!(s, "{p} vis={:?} filhos={:?}", ctx.ui_visible(&p), ctx.ui_child_count(&p));
        }
    }
    log(&s);
}

impl StableExtension for Client {
    fn on_init(&self, _ctx: &mut StableClient<'_>) {
        if let Some(p) = log_path() {
            let _ = fs::remove_file(p);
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

        let mut pressed = [false; 3];
        for (i, key) in ["O", "I", "P"].iter().enumerate() {
            let down = ctx.key_pressed(key);
            pressed[i] = down && !st.keys_down[i];
            st.keys_down[i] = down;
        }
        let [toggle, house, probe] = pressed;

        let tab = ctx.client_main_tab();
        if tab != st.tab {
            log(&format!(
                "aba {:?} -> {:?} (casa do mod ainda existe: {})",
                st.tab,
                tab,
                ctx.ui_exists(HOUSE_WRAP)
            ));
            st.tab = tab;
            st.since_change = 0;
            MENU.store(0, Ordering::Relaxed);
            if st.house {
                st.house = false;
                toggle_house(ctx, false);
            }
        }
        if house {
            st.house = !st.house;
            st.since_change = 0;
            toggle_house(ctx, st.house);
        }
        if toggle {
            st.off = !st.off;
            st.since_change = 0;
            log(&format!("modo clássico: {}", !st.off));
            if st.off {
                MENU.store(0, Ordering::Relaxed);
                st.menu = 0;
                restore(ctx);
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
            let changed = menu != st.menu;
            if changed {
                st.menu = menu;
                st.since_change = 0;
            }
            show_menu(ctx, menu, changed);
        }

        st.since_change = st.since_change.saturating_add(1);
        if st.since_change == 60 {
            let why = format!("menu={} off={} casa={}", st.menu, st.off, st.house);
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
