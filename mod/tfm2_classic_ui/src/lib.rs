//! TFM2 Classic UI: gerenciamento no estilo do Teamfight Manager 1.
//!
//! Barra de botões embaixo; cada um abre um painel do mod por cima da tela. A API
//! não troca de aba, então o item do painel aperta o atalho do próprio jogo
//! (lido do menu lateral, que fica escondido). Teclas: O liga/desliga, P loga.
//!
//! Aprendido no jogo (0.8.0):
//! - criar a casa (`gaming_house_bg`) fora da aba dela dá panic e fecha o jogo;
//! - o clique segue a ordem da árvore, não o `z`: o que abre por cima precisa ser
//!   criado depois do conteúdo (aqui, direto em `main`).

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use mod_api_stable::{declare_stable_mod, ClientSceneKindV1, StableClient, StableExtension, StableHost, StableMod};

mod keys;

const MOD_ID: &str = "tfm2_classic_ui";

const SIDEBAR: &str = "main.top.left";
const BAR: &str = "main.classic_bar";
const MENU_PANEL: &str = "main.classic_menu";
const CONTENT: &str = "main.top.right";

const SCREEN_W: u32 = 1920;
const SCREEN_H: u32 = 1080;
const BAR_H: u32 = 48;
/// Com o menu lateral escondido o conteúdo vai para x=0: centraliza. O y é menor
/// que o original (56) para a barra não cobrir o rodapé das telas.
const CONTENT_POS: (u32, u32) = ((SCREEN_W - 1656) / 2, 40);
const CONTENT_POS_GAME: (u32, u32) = (0, 56);

const BUTTON_X: u32 = 28;
const BUTTON_W: u32 = 360;
const BUTTON_GAP: u32 = 16;
const PANEL_W: u32 = 280;
const SIDEBAR_W: u32 = 264;
const ROW_H: u32 = 40;
const ROW_GAP: u32 = 4;

/// O atalho vai primeiro com o menu lateral escondido (sem piscar). Se a aba não
/// mudar em `KEY_WAIT` frames, repete com ele visível.
const KEY_WAIT: u32 = 15;
/// Frames para o menu reaparecer antes de repetir a tecla.
const KEY_SHOWN_AT: u32 = 2;
/// Frames parado na Home antes de abrir a Gaming House sozinho.
const HOUSE_DELAY: u32 = 5;

/// (botão da barra, item do menu lateral, chave do texto no jogo). Os itens são
/// identificados pela posição nesta lista. O Messenger não tem atalho: é clicado.
const MESSENGER: &str = "news_category.messenger";
const ITEMS: &[(usize, &str, &str)] = &[
    (0, "team_category.roaster", "roaster"),
    (0, "team_category.coach", "coach"),
    (0, "team_category.training", "training"),
    (0, "team_category.academy", "academy"),
    (0, "house_category.house", "house"),
    (1, "recruit_category.recruitment", "recruitment"),
    (1, "recruit_category.solorank", "solorank"),
    (1, "info_category.facility", "facility"),
    (1, "info_category.finance", "finance"),
    (1, "info_category.sponsor", "sponsor"),
    (1, "info_category.fan", "fan"),
    (1, "info_category.information", "information"),
    (2, "schedule_category.schedule", "schedule"),
    (2, "schedule_category.rank", "rank"),
    (3, "home.home", "home"),
    (3, "news_category.news", "news"),
    (3, MESSENGER, "messenger"),
    (4, "etc_category.game_info", "game_info"),
    (4, "etc_category.statistics", "statistics"),
    (4, "etc_category.records", "records"),
];
const HOUSE_ITEM: usize = 4;

/// Frames do clique simulado: mover o cursor, mexer 1 px (hover), apertar, soltar e
/// só depois devolver: devolvendo junto com a soltura o jogo não registra o clique.
const MOUSE_MOVE: u32 = 3;
const MOUSE_NUDGE: u32 = 5;
const MOUSE_DOWN: u32 = 9;
const MOUSE_UP: u32 = 13;
const MOUSE_BACK: u32 = 20;
/// Onde clicar no botão do menu lateral: à esquerda, onde o conteúdo não o cobre.
const CLICK_X: f32 = 40.0;

/// Chaves dos botões da barra em text/ui.i18n.
const GROUPS: &[&str] = &["team", "management", "competition", "game", "system"];

/// Botão da barra e item do painel clicados (índice + 1). Os handlers só gravam
/// aqui: se a UI for recriada e um clique tiver dois handlers, vale uma vez só.
static CLICKED_BAR: AtomicUsize = AtomicUsize::new(0);
static CLICKED_ITEM: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct State {
    /// Cena atual e frames nela (levantamento para a van antes da partida).
    scene: Option<ClientSceneKindV1>,
    scene_frames: u32,
    off: bool,
    keys_down: [bool; 2],
    tab: Option<String>,
    /// Painel aberto: 0 = nenhum, n = GROUPS[n - 1].
    menu: usize,
    /// Atalho em andamento: (tecla, frames desde o pedido, menu lateral visível).
    sending: Option<(u8, u32, bool)>,
    /// Clique simulado no Messenger: (frame, posição do cursor a devolver).
    clicking: Option<(u32, (i32, i32))>,
    /// Ainda falta abrir a Gaming House desde a última entrada no gerenciamento.
    house_opened: bool,
    home_frames: u32,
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

fn set_visible(ctx: &mut StableClient<'_>, path: &str, visible: bool) {
    if ctx.ui_visible(path) == Some(!visible) {
        ctx.ui_set_visible(path, visible);
    }
}

fn register(ctx: &mut StableClient<'_>, path: &str, target: &'static AtomicUsize, index: usize) {
    let ok = ctx.ui_register_click(path, "", move |_| target.store(index + 1, Ordering::Relaxed));
    if !ok {
        log(&format!("clique não registrado: {path}"));
    }
}

fn button(id: &str, pos: &str, width: u32, text: &str, children: &str) -> String {
    format!(
        " #{id}:color_icon_button {{ @\"asset/base/style/main#tertiary_button\"; {pos} width: {width}px; \
         height: {ROW_H}px; text: {{ text: \"{text}\"; font: \"asset/base/font/set/bold\"; size: 18; \
         align_x: Center; align_y: Center; }} {children} }}"
    )
}

fn spawn_bar(ctx: &mut StableClient<'_>) {
    let mut src = format!(
        "classic_bar:color {{ width: {SCREEN_W}px; height: {BAR_H}px; anchor_y: 1; pivot_y: 1; color: #fffffeff; \
         child_type: LeftToRight {{ spacing: {BUTTON_GAP}px; }}"
    );
    for (i, key) in GROUPS.iter().enumerate() {
        let x = if i == 0 { BUTTON_X } else { 0 };
        let text = format!("#asset/{MOD_ID}/text/ui?bar.{key}");
        src.push_str(&button(&format!("b{i}"), &format!("x: {x}px; y: 4px;"), BUTTON_W, &text, ""));
    }
    src.push_str(" }");
    let spawned = ctx.ui_spawn_source("main", &src);
    log(&format!("barra criada: {spawned}"));
    for i in 0..GROUPS.len() {
        register(ctx, &format!("{BAR}.b{i}"), &CLICKED_BAR, i);
    }
}

/// Atalho do item como o jogo mostra no menu lateral (respeita teclas remapeadas).
fn shortcut(ctx: &mut StableClient<'_>, item: usize) -> Option<(String, u8)> {
    let (_, node, _) = ITEMS.get(item)?;
    let name = ctx.ui_text(&format!("{SIDEBAR}.{node}.data.key"))?;
    let code = keys::virtual_key(&name)?;
    Some((name, code))
}

fn close_panel(ctx: &mut StableClient<'_>, st: &mut State) {
    st.menu = 0;
    ctx.ui_remove_node(MENU_PANEL);
}

/// Painel do grupo, logo acima do botão que o abriu. Criado em `main`, depois do
/// conteúdo: fica por cima e recebe os cliques.
fn open_panel(ctx: &mut StableClient<'_>, st: &mut State, menu: usize) {
    close_panel(ctx, st);
    let group = menu - 1;
    let mut rows = String::new();
    let mut spawned = vec![];
    for (i, (_, node, key)) in ITEMS.iter().enumerate().filter(|(_, it)| it.0 == group) {
        let name = match shortcut(ctx, i) {
            Some((name, _)) => name,
            None if *node == MESSENGER => String::new(),
            None => continue,
        };
        let label = format!(
            "#key:label {{ @\"asset/base/style/main#label\"; anchor_x: 1; pivot_x: 1; x: -12px; width: 50px; \
             height: {ROW_H}px; align_x: Right; align_y: Center; size: 16; color: #667085ff; \
             ignore_event: true; text: \"{name}\"; }}"
        );
        let text = format!("#asset/base/text/ui?main.{key}");
        rows.push_str(&button(&format!("r{i}"), "x: 4px;", PANEL_W - 8, &text, &label));
        spawned.push(i);
    }
    let height = spawned.len() as u32 * (ROW_H + ROW_GAP) + ROW_GAP;
    let x = BUTTON_X + group as u32 * (BUTTON_W + BUTTON_GAP) + (BUTTON_W - PANEL_W) / 2;
    let y = SCREEN_H - BAR_H - height;
    let src = format!(
        "classic_menu:color {{ x: {x}px; y: {y}px; width: {PANEL_W}px; height: {height}px; color: #fffffeff; \
         child_type: TopToBottom {{ spacing: {ROW_GAP}px; }}{rows} }}"
    );
    let ok = ctx.ui_spawn_source("main", &src);
    log(&format!("painel {menu} ({} itens): {ok}", spawned.len()));
    for i in spawned {
        register(ctx, &format!("{MENU_PANEL}.r{i}"), &CLICKED_ITEM, i);
    }
    st.menu = menu;
}

fn send_item(ctx: &mut StableClient<'_>, st: &mut State, item: usize) {
    if ITEMS.get(item).is_some_and(|it| it.1 == MESSENGER) {
        st.clicking = Some((0, (0, 0)));
        return;
    }
    match shortcut(ctx, item) {
        Some((name, code)) => {
            log(&format!("atalho pedido: {name}"));
            st.sending = Some((code, 0, false));
        }
        None => log(&format!("item {item} sem atalho")),
    }
}

/// Um frame do clique no botão original do Messenger (o menu já está visível).
fn click_messenger(ctx: &mut StableClient<'_>, frame: u32, mut cursor: (i32, i32)) -> Option<(u32, (i32, i32))> {
    match frame {
        MOUSE_MOVE => {
            let rect = ctx.ui_node_rect(&format!("{SIDEBAR}.{MESSENGER}"));
            let moved = rect.and_then(|(x, y, _, h)| keys::move_cursor(x + CLICK_X, y + h / 2.0));
            log(&format!("messenger: retângulo={rect:?} (antes, alvo, janela)={moved:?}"));
            cursor = moved?.0;
        }
        MOUSE_DOWN => keys::mouse_button(true),
        MOUSE_NUDGE => keys::nudge(),
        MOUSE_UP => keys::mouse_button(false),
        MOUSE_BACK => {
            keys::set_cursor(cursor);
            return None;
        }
        _ => {}
    }
    Some((frame + 1, cursor))
}

/// Registra cada cena nova e os dois primeiros níveis da UI dela, uma vez por
/// troca: é onde a van/ônibus antes da partida vai ter de ser desenhada.
fn probe_scene(ctx: &mut StableClient<'_>, st: &mut State) {
    let scene = ctx.client_scene_kind();
    if scene != st.scene {
        log(&format!("cena {:?} -> {scene:?}", st.scene));
        st.scene = scene;
        st.scene_frames = 0;
    }
    st.scene_frames = st.scene_frames.saturating_add(1);
    if st.scene_frames != 30 || scene == Some(ClientSceneKindV1::Main) {
        return;
    }
    for root in ctx.ui_child_names("") {
        let children: Vec<String> = ctx
            .ui_child_names(&root)
            .iter()
            .map(|c| format!("{c} {:?}", ctx.ui_node_rect(&format!("{root}.{c}"))))
            .collect();
        log(&format!("  {root}: {children:?}"));
    }
}

/// Devolve a tela ao estado original do jogo.
fn restore(ctx: &mut StableClient<'_>, st: &mut State) {
    close_panel(ctx, st);
    st.sending = None;
    st.clicking = None;
    ctx.ui_remove_node(BAR);
    let (x, y) = CONTENT_POS_GAME;
    ctx.ui_set_properties(CONTENT, &format!("x: {x}px; y: {y}px;"));
    set_visible(ctx, SIDEBAR, true);
}

fn dump(ctx: &mut StableClient<'_>) {
    let mut s = format!("---- tecla P | aba={:?}\n", ctx.client_main_tab());
    for p in ["main", SIDEBAR, CONTENT, "main.bottom", BAR, MENU_PANEL] {
        let _ = writeln!(s, "{p} vis={:?} rect={:?}", ctx.ui_visible(p), ctx.ui_node_rect(p));
    }
    for (i, (_, node, _)) in ITEMS.iter().enumerate() {
        let _ = writeln!(s, "{node} atalho={:?}", shortcut(ctx, i).map(|k| k.0));
    }
    log(&s);
}

fn update(ctx: &mut StableClient<'_>, st: &mut State) {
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
        st.sending = None;
        close_panel(ctx, st);
    }
    if probe {
        dump(ctx);
    }
    if toggle {
        st.off = !st.off;
        log(&format!("modo clássico: {}", !st.off));
        if st.off {
            restore(ctx, st);
        }
    }
    if st.off {
        return;
    }

    if !ctx.ui_exists(BAR) {
        st.menu = 0;
        spawn_bar(ctx);
    }
    let bar = CLICKED_BAR.swap(0, Ordering::Relaxed);
    if bar != 0 {
        if bar == st.menu {
            close_panel(ctx, st);
        } else {
            open_panel(ctx, st, bar);
        }
    }
    let item = CLICKED_ITEM.swap(0, Ordering::Relaxed);
    if item != 0 {
        close_panel(ctx, st);
        send_item(ctx, st, item - 1);
    }

    // Abre na Gaming House: uma vez por entrada no gerenciamento, se caiu na Home.
    if !st.house_opened {
        if st.tab.as_deref() == Some("Home") {
            st.home_frames += 1;
            if st.home_frames >= HOUSE_DELAY && keys::game_focused() {
                st.house_opened = true;
                send_item(ctx, st, HOUSE_ITEM);
            }
        } else if st.tab.is_some() {
            st.house_opened = true;
        }
    }

    if let Some((code, frame, shown)) = st.sending {
        if frame == if shown { KEY_SHOWN_AT } else { 0 } {
            log(&format!("atalho enviado (menu visível: {shown}): {}", keys::tap(code)));
        }
        st.sending = match (frame < KEY_WAIT, shown) {
            (true, _) => Some((code, frame + 1, shown)),
            (false, false) => Some((code, 0, true)),
            (false, true) => None,
        };
    }
    if let Some((frame, cursor)) = st.clicking {
        st.clicking = click_messenger(ctx, frame, cursor);
    }

    let sidebar = st.clicking.is_some() || matches!(st.sending, Some((_, _, true)));
    set_visible(ctx, SIDEBAR, sidebar);
    // Com o menu visível o layout empurra o conteúdo: compensa para a tela não pular.
    let (x, y) = CONTENT_POS;
    let x = x as i32 - if sidebar { SIDEBAR_W as i32 } else { 0 };
    ctx.ui_set_properties(CONTENT, &format!("x: {x}px; y: {y}px;"));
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
        if ctx.is_in_game() {
            probe_scene(ctx, &mut st);
        }
        if !ctx.is_in_game()
            || ctx.client_scene_kind() != Some(ClientSceneKindV1::Main)
            || !ctx.ui_exists(SIDEBAR)
        {
            CLICKED_BAR.store(0, Ordering::Relaxed);
            CLICKED_ITEM.store(0, Ordering::Relaxed);
            st.menu = 0;
            st.sending = None;
            st.clicking = None;
            st.tab = None;
            st.house_opened = false;
            st.home_frames = 0;
            return;
        }
        update(ctx, &mut st);
    }
}

fn init(_host: &StableHost) -> StableMod {
    let mut decl = StableMod::new(MOD_ID);
    decl.set_extension(Client::default());
    decl
}

declare_stable_mod!(init);
