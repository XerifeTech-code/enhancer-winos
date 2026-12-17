// Enhancer WinOS - módulo carregado dentro da barra de tarefas original do Windows 11 (explorer.exe).
// Entra pela API oficial de diagnóstico XAML (o mesmo meio usado por Windhawk/TranslucentTB) e altera
// as peças da própria barra. As animações rodam no motor de composição do Windows (thread própria,
// 60-120 quadros por segundo), sem travar a barra.
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code, clippy::all)]

#[allow(warnings)]
mod bindings;
use bindings::*;

use serde::Deserialize;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use windows_core::{implement, IInspectable, IUnknown, IUnknownImpl, Interface, Ref, BOOL, GUID, HRESULT, HSTRING};
use windows_numerics::{Vector2, Vector3};

pub const CLSID_ENHANCER: GUID = GUID::from_u128(0x5e7a1c0d_8b2f_4d6e_9a31_c0ffee0a11ce);

// ---------- configuração (config\barra.json, relida ao vivo) ----------
#[derive(Deserialize, Clone, PartialEq)]
#[serde(default)]
struct Config {
    lupa: bool,
    lupa_max: f32,
    lupa_raio: f32,
    afastar: bool,
    subir: f32,
    pulo: bool,
    animar_icones: bool,
    vidro: String, // "windows" (material da própria barra), "acrilico" ou "escuro"
    ponto_discreto: bool,
    esconder_pesquisa: bool,
    esconder_visao_tarefas: bool,
    esconder_widgets: bool,
    auto_esconder: bool,
    menu_iniciar: bool,
    central: bool,
    icone_tamanho: f32, // tamanho base dos ícones (1 = normal do Windows)
    cor_vidro: String,  // cor da pílula quando vidro = "cor" (#RRGGBB)
    transparencia: f32, // 0 = sólido, 1 = bem transparente (vidro colorido/acrílico/escuro)
    pilhas: bool,       // Downloads e Lixeira no fim do Dock
}
impl Default for Config {
    fn default() -> Self {
        Config {
            lupa: true, lupa_max: 1.4, lupa_raio: 120.0, afastar: true, subir: 2.0, pulo: true,
            animar_icones: true, vidro: "windows".into(), ponto_discreto: true, esconder_pesquisa: true,
            esconder_visao_tarefas: false, esconder_widgets: true, auto_esconder: false, menu_iniciar: true, central: true,
            icone_tamanho: 1.0, cor_vidro: "#6d28d9".into(), transparencia: 0.6, pilhas: false,
        }
    }
}

static ATIVO: AtomicBool = AtomicBool::new(false);
static DIAG: AtomicUsize = AtomicUsize::new(0);
static LOG_LINHAS: AtomicUsize = AtomicUsize::new(0);
static CLIQUE_PENDENTE: AtomicBool = AtomicBool::new(false);
static CONFIG: Mutex<Option<Config>> = Mutex::new(None);
// Objetos de composição podem ser usados de qualquer thread
static MOUSE: Mutex<Option<CompositionPropertySet>> = Mutex::new(None);
static COMPOSITOR: Mutex<Option<Compositor>> = Mutex::new(None);
static DESPACHANTE: Mutex<Option<CoreDispatcher>> = Mutex::new(None);

fn log(msg: &str) {
    if LOG_LINHAS.fetch_add(1, Ordering::Relaxed) > 4000 { return; }
    let p = std::env::temp_dir().join("enhancer-barra.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{msg}");
    }
}

fn h(s: &str) -> HSTRING { HSTRING::from(s) }
fn cfg() -> Config { CONFIG.lock().ok().and_then(|c| c.clone()).unwrap_or_default() }
fn mouse() -> Option<CompositionPropertySet> { MOUSE.lock().ok().and_then(|m| m.clone()) }
fn compositor() -> Option<Compositor> { COMPOSITOR.lock().ok().and_then(|c| c.clone()) }

windows_core::link!("kernel32.dll" "system" fn GetModuleHandleExW(f: u32, n: *const u16, m: *mut *mut c_void) -> i32);
windows_core::link!("kernel32.dll" "system" fn GetModuleFileNameW(m: *mut c_void, b: *mut u16, n: u32) -> u32);

fn pasta_config() -> PathBuf {
    // a DLL fica em <instalação>\bin ; a configuração em <instalação>\config\barra.json
    let mut m: *mut c_void = std::ptr::null_mut();
    let mut buf = [0u16; 1024];
    unsafe {
        GetModuleHandleExW(4 | 2, pasta_config as *const u16, &mut m);
        let n = GetModuleFileNameW(m, buf.as_mut_ptr(), 1024) as usize;
        let dll = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
        dll.parent().and_then(|p| p.parent()).map(|p| p.join("config").join("barra.json")).unwrap_or_default()
    }
}

fn ler_config() -> Config {
    std::fs::read_to_string(pasta_config()).ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

fn diag() -> Option<IXamlDiagnostics> {
    let p = DIAG.load(Ordering::Acquire);
    if p == 0 { return None; }
    unsafe { IXamlDiagnostics::from_raw_borrowed(&(p as *mut c_void)).cloned() }
}

fn chave<T: Interface>(o: &T) -> usize { o.cast::<IUnknown>().map(|u| u.as_raw() as usize).unwrap_or(0) }

// ---------- estado (vive na thread da interface da barra) ----------
struct Icone {
    visual: Visual,
    props: CompositionPropertySet,
    botao: UIElement,
    centro: f32,
}

#[derive(Default)]
struct Estado {
    inicio: Option<Instant>,
    tipos: HashMap<u64, (String, String, u64)>, // handle -> (tipo, nome, pai)
    raiz: Option<Grid>,
    repetidor: Option<FrameworkElement>,
    pilula: Option<Border>,
    pilula_visual: Option<Visual>,
    fundo_original: Option<Brush>,
    borda_original: Option<Brush>,
    icones: HashMap<usize, Icone>, // botão -> ícone animado
    novos: HashSet<usize>,         // botões que acabaram de aparecer (app aberto)
    ocultaveis: Vec<(String, UIElement)>,
    indicadores: Vec<FrameworkElement>,
    preparado: bool,
    botao_iniciar: Option<UIElement>,
    capa_iniciar: Option<Border>,
    botao_central: Option<UIElement>,
    capa_central: Option<Border>,
    botao_notif: Option<UIElement>,
    capa_notif: Option<Border>,
    cand_raiz: Vec<u64>, // grades da barra vistas (o Windows recria a barra ao trocar tema/fundo)
    cand_rep: Vec<u64>,
    pilhas: Vec<(Border, Icone, TranslateTransform)>, // Downloads e Lixeira (andam por deslocamento visual: não mexem no layout da barra)
}

static LEITOR: AtomicBool = AtomicBool::new(false);
static CONFERIR_PENDENTE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static ESTADO: RefCell<Estado> = RefCell::new(Estado::default());
    static RAJADA: std::cell::Cell<(Option<Instant>, u32)> = const { std::cell::Cell::new((None, 0)) };
}

// Freio: se a barra pede para se redesenhar muitas vezes seguidas, o Dock não mexe em nada até ela assentar.
// (Mexer a cada redesenho, sem parar, faz o próprio Windows derrubar a barra: erro 0xC000027B no Windows.UI.Xaml.)
fn rajada_demais() -> bool {
    RAJADA.with(|r| {
        let (ini, n) = r.get();
        let agora = Instant::now();
        let (ini, n) = match ini { Some(i) if agora.duration_since(i).as_millis() < 150 => (i, n + 1), _ => (agora, 1) };
        r.set((Some(ini), n));
        if n == 21 { log("barra redesenhando sem parar: Dock esperando ela assentar"); }
        n > 20
    })
}

fn proteger<F: FnOnce()>(f: F) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
}

fn cor(a: u8, r: u8, g: u8, b: u8) -> Option<Brush> {
    SolidColorBrush::CreateInstanceWithColor(Color { A: a, R: r, G: g, B: b }).ok().and_then(|s| s.cast::<Brush>().ok())
}

fn nome_classe(o: &DependencyObject) -> String {
    o.cast::<IInspectable>().ok().and_then(|i| i.GetRuntimeClassName().ok()).map(|h| String::from_utf16_lossy(&h)).unwrap_or_default()
}

fn ms(x: i64) -> TimeSpan { TimeSpan { Duration: x * 10_000 } }

// ---------- motor de animação ----------
fn preparar_composicao(e: &mut Estado) {
    if e.preparado { return; }
    let Some(raiz) = e.raiz.clone() else { return };
    let Ok(ui) = raiz.cast::<UIElement>() else { return };
    let Ok(v) = ElementCompositionPreview::GetElementVisual(&ui) else { return };
    let Ok(comp) = v.Compositor() else { return };
    let Ok(m) = comp.CreatePropertySet() else { return };
    let c = cfg();
    for (k, val) in [("x", -10000.0), ("ativo", 0.0), ("max", c.lupa_max), ("raio", c.lupa_raio),
                     ("afasta", if c.afastar { 1.0 } else { 0.0 }), ("sobe", c.subir), ("w", 44.0), ("pw", 1.0),
                     ("liga", if c.lupa { 1.0 } else { 0.0 }), ("base", c.icone_tamanho.clamp(0.8, 1.35))] {
        let _ = m.InsertScalar(&h(k), val);
    }
    *MOUSE.lock().unwrap() = Some(m);
    *COMPOSITOR.lock().unwrap() = Some(comp);
    if let Ok(d) = raiz.cast::<DependencyObject>().and_then(|d| d.Dispatcher()) { *DESPACHANTE.lock().unwrap() = Some(d); }
    e.preparado = true;
    if !LEITOR.swap(true, Ordering::AcqRel) { iniciar_leitor_mouse(); }
    log("motor de animacao pronto");
}

fn expressao(comp: &Compositor, texto: &str, m: &CompositionPropertySet, p: Option<&CompositionPropertySet>) -> Option<ExpressionAnimation> {
    let a = comp.CreateExpressionAnimationWithExpression(&h(texto)).ok()?;
    let _ = a.SetReferenceParameter(&h("m"), m);
    if let Some(p) = p { let _ = a.SetReferenceParameter(&h("p"), p); }
    Some(a)
}

// f = quanto o ícone está perto do mouse (1 = em cima, 0 = longe), em curva de cosseno como no macOS
const F: &str = "((Cos(Min(Abs(m.x - p.c) / m.raio, 1) * 3.14159265) + 1) / 2)";

fn animar_icone(comp: &Compositor, m: &CompositionPropertySet, ic: &Icone) {
    let s = format!("m.base * (1 + (m.max - 1) * m.ativo * m.liga * {F}) * (0.35 + 0.65 * p.entrada)");
    if let Some(a) = expressao(comp, &format!("Vector3({s}, {s}, 1)"), m, Some(&ic.props)) {
        let _ = ic.visual.StartAnimation(&h("Scale"), &a);
    }
    let tx = "m.afasta * m.ativo * m.liga * (m.max - 1) * m.w * 0.5 * Clamp((p.c - m.x) / m.raio, -1, 1)";
    let ty = format!("0 - m.sobe * m.ativo * m.liga * {F} - p.pulo + (1 - p.entrada) * 14");
    if let Some(a) = expressao(comp, &format!("Vector3({tx}, {ty}, 0)"), m, Some(&ic.props)) {
        let _ = ic.visual.StartAnimation(&h("Translation"), &a);
    }
}

fn keyframes(comp: &Compositor, quadros: &[(f32, f32)], duracao: i64, mola: bool) -> Option<ScalarKeyFrameAnimation> {
    let a = comp.CreateScalarKeyFrameAnimation().ok()?;
    // curva com leve "passada do ponto" = efeito de mola
    let ease = if mola {
        comp.CreateCubicBezierEasingFunction(Vector2 { x: 0.34, y: 1.56 }, Vector2 { x: 0.64, y: 1.0 }).ok()
    } else {
        comp.CreateCubicBezierEasingFunction(Vector2 { x: 0.25, y: 0.1 }, Vector2 { x: 0.25, y: 1.0 }).ok()
    };
    for &(t, v) in quadros {
        match &ease { Some(e) => { let _ = a.InsertKeyFrameWithEasingFunction(t, v, e); } None => { let _ = a.InsertKeyFrame(t, v); } }
    }
    let _ = a.SetDuration(ms(duracao));
    Some(a)
}

fn animar_valor(alvo: &CompositionPropertySet, nome: &str, quadros: &[(f32, f32)], duracao: i64, mola: bool) {
    let Some(comp) = compositor() else { return };
    if let Some(a) = keyframes(&comp, quadros, duracao, mola) { let _ = alvo.StartAnimation(&h(nome), &a); }
}

// ---------- ícones: descoberta e posição ----------
fn icone_do_botao(o: &DependencyObject, prof: u32) -> Option<UIElement> {
    if prof > 8 { return None; }
    let n = VisualTreeHelper::GetChildrenCount(o).ok()?;
    for i in 0..n {
        let Ok(f) = VisualTreeHelper::GetChild(o, i) else { continue };
        let c = nome_classe(&f);
        if c.ends_with(".Image") || c.ends_with("AnimatedVisualPlayer") { return f.cast::<UIElement>().ok(); }
        if let Some(x) = icone_do_botao(&f, prof + 1) { return Some(x); }
    }
    None
}

fn achar_por_nome(o: &DependencyObject, nome: &str, prof: u32) -> Option<FrameworkElement> {
    if prof > 8 { return None; }
    let n = VisualTreeHelper::GetChildrenCount(o).ok()?;
    for i in 0..n {
        let Ok(f) = VisualTreeHelper::GetChild(o, i) else { continue };
        if let Ok(fe) = f.cast::<FrameworkElement>() {
            if fe.Name().map(|n| n == nome).unwrap_or(false) { return Some(fe); }
        }
        if let Some(x) = achar_por_nome(&f, nome, prof + 1) { return Some(x); }
    }
    None
}

fn botoes_visiveis(e: &Estado) -> Vec<(UIElement, f64, f64)> {
    let mut v = vec![];
    let (Some(rep), Some(raiz)) = (e.repetidor.as_ref(), e.raiz.as_ref()) else { return v };
    let (Ok(rep_obj), Ok(raiz_ui)) = (rep.cast::<DependencyObject>(), raiz.cast::<UIElement>()) else { return v };
    let n = VisualTreeHelper::GetChildrenCount(&rep_obj).unwrap_or(0);
    for i in 0..n {
        let Ok(b) = VisualTreeHelper::GetChild(&rep_obj, i) else { continue };
        let (Ok(fe), Ok(ui)) = (b.cast::<FrameworkElement>(), b.cast::<UIElement>()) else { continue };
        if ui.Visibility().map(|v| v != Visibility::Visible).unwrap_or(true) { continue; }
        let w = fe.ActualWidth().unwrap_or(0.0);
        if w < 1.0 { continue; }
        let Ok(t) = ui.TransformToVisual(&raiz_ui) else { continue };
        let Ok(pt) = t.TransformPoint(Point { X: 0.0, Y: 0.0 }) else { continue };
        v.push((ui, pt.X as f64, w));
    }
    v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    // maior grupo de botões colados (ignora botões soltos)
    let mut grupos: Vec<Vec<(UIElement, f64, f64)>> = vec![];
    for it in v {
        match grupos.last_mut() {
            Some(g) if it.1 - (g.last().unwrap().1 + g.last().unwrap().2) < 24.0 => g.push(it),
            _ => grupos.push(vec![it]),
        }
    }
    let mut g = grupos.into_iter().max_by_key(|g| g.len()).unwrap_or_default();
    // o botão Iniciar sempre fica dentro da pílula (às vezes o Windows deixa um vão maior antes dele)
    if let (Some(ini), Some(prim)) = (e.botao_iniciar.as_ref(), g.first().map(|p| p.1)) {
        let ki = chave(ini);
        if !g.iter().any(|b| chave(&b.0) == ki) && ini.Visibility().map(|v| v == Visibility::Visible).unwrap_or(false) {
            let w = ini.cast::<FrameworkElement>().and_then(|f| f.ActualWidth()).unwrap_or(0.0);
            if let Ok(pt) = ini.TransformToVisual(&raiz_ui).and_then(|t| t.TransformPoint(Point { X: 0.0, Y: 0.0 })) {
                let x = pt.X as f64;
                if w >= 1.0 && x < prim && prim - (x + w) < 160.0 { g.insert(0, (ini.clone(), x, w)); }
            }
        }
    }
    g
}

fn atualizar_layout(e: &mut Estado) {
    if !e.preparado { return; }
    if rajada_demais() { return; }
    let (Some(m), Some(comp)) = (mouse(), compositor()) else { return };
    let botoes = botoes_visiveis(e);
    if botoes.is_empty() { return; }
    let c = cfg();
    for (b, x, w) in &botoes {
        let kb = chave(b);
        let centro = (*x + *w / 2.0) as f32;
        if !e.icones.contains_key(&kb) {
            let Ok(bobj) = b.cast::<DependencyObject>() else { continue };
            let Some(icone) = icone_do_botao(&bobj, 0) else { continue };
            let _ = ElementCompositionPreview::SetIsTranslationEnabled(&icone, true);
            let Ok(visual) = ElementCompositionPreview::GetElementVisual(&icone) else { continue };
            let Ok(props) = comp.CreatePropertySet() else { continue };
            let novo = e.novos.remove(&kb) && c.animar_icones;
            let _ = props.InsertScalar(&h("c"), centro);
            let _ = props.InsertScalar(&h("pulo"), 0.0);
            let _ = props.InsertScalar(&h("entrada"), if novo { 0.0 } else { 1.0 });
            let ic = Icone { visual, props, botao: b.clone(), centro };
            animar_icone(&comp, &m, &ic);
            if novo { animar_valor(&ic.props, "entrada", &[(0.0, 0.0), (1.0, 1.0)], 420, true); }
            // saída suave quando o app fecha
            if c.animar_icones {
                if let Some(a) = keyframes(&comp, &[(0.0, 1.0), (1.0, 0.0)], 220, false) {
                    let _ = a.SetTarget(&h("Opacity"));
                    if let Ok(base) = a.cast::<ICompositionAnimationBase>() { let _ = ElementCompositionPreview::SetImplicitHideAnimation(b, &base); }
                }
            }
            // ponto de "app aberto" mais discreto
            if let Some(ind) = achar_por_nome(&bobj, "RunningIndicator", 0) {
                if c.ponto_discreto { let _ = ind.SetMaxWidth(8.0); }
                e.indicadores.push(ind);
            }
            e.icones.insert(kb, ic);
        }
        if let Some(ic) = e.icones.get_mut(&kb) {
            if (ic.centro - centro).abs() > 0.5 { ic.centro = centro; let _ = ic.props.InsertScalar(&h("c"), centro); }
            // centro da escala: meio da base do ícone (cresce para cima)
            if let Ok(s) = ic.visual.Size() {
                let _ = ic.visual.SetCenterPoint(Vector3 { x: s.x / 2.0, y: s.y, z: 0.0 });
            }
        }
    }
    let _ = m.InsertScalar(&h("w"), botoes[botoes.len() - 1].2 as f32);
    posicionar_pilula(e, &botoes);
    criar_capa_iniciar(e);
    posicionar_capa_iniciar(e);
    if e.capa_central.is_none() { e.capa_central = criar_capa(e.botao_central.clone(), "Enhancer WinOS - Central", WM_ENHANCER_CENTRAL, 0x41); }
    posicionar_capa(e.capa_central.as_ref(), e.botao_central.as_ref());
    if e.capa_notif.is_none() { e.capa_notif = criar_capa(e.botao_notif.clone(), "Enhancer WinOS - Notificações", WM_ENHANCER_NOTIF, 0x4E); }
    posicionar_capa(e.capa_notif.as_ref(), e.botao_notif.as_ref());
    if cfg().pilhas { criar_pilhas(e); }
    posicionar_pilhas(e, &botoes);
}

// ---------- pílula com o vidro da própria barra do Windows ----------
fn pincel_vidro(e: &Estado, c: &Config) -> Option<Brush> {
    match c.vidro.as_str() {
        "acrilico" => {
            let a = AcrylicBrush::new().ok()?;
            let _ = a.SetBackgroundSource(AcrylicBackgroundSource::HostBackdrop);
            let _ = a.SetTintColor(Color { A: 255, R: 0x20, G: 0x20, B: 0x2A });
            let _ = a.SetTintOpacity(0.5 * (1.0 - c.transparencia.clamp(0.0, 1.0) as f64) + 0.05);
            a.cast::<Brush>().ok()
        }
        "escuro" => cor((0xF0 as f32 * (1.0 - c.transparencia.clamp(0.0, 0.9) * 0.6)) as u8, 0x1C, 0x1C, 0x24),
        "cor" => {
            let hex = c.cor_vidro.trim_start_matches('#');
            let v = u32::from_str_radix(hex, 16).unwrap_or(0x6d28d9);
            let (r, g, b) = ((v >> 16) as u8, (v >> 8) as u8, v as u8);
            let a = AcrylicBrush::new().ok()?;
            let _ = a.SetBackgroundSource(AcrylicBackgroundSource::HostBackdrop);
            let _ = a.SetTintColor(Color { A: 255, R: r, G: g, B: b });
            // cores muito escuras viram um bloco preto: elas ganham um pouco mais de transparência
            let claro = (r as f64 * 0.3 + g as f64 * 0.59 + b as f64 * 0.11) / 255.0;
            let op = (1.0 - c.transparencia.clamp(0.0, 1.0) as f64) * (0.55 + 0.35 * claro);
            let _ = a.SetTintOpacity(op.max(0.05));
            let _ = a.SetTintLuminosityOpacity(Some(op * 0.7));
            let _ = a.SetFallbackColor(Color { A: 0xC0, R: r, G: g, B: b });
            a.cast::<Brush>().ok()
        }
        _ => e.fundo_original.clone().or_else(|| cor(0xB0, 0x20, 0x20, 0x28)),
    }
}

fn criar_pilula(e: &mut Estado) {
    if e.pilula.is_some() { return; }
    let (Some(raiz), Some(_)) = (e.raiz.clone(), e.repetidor.clone()) else { return };
    let Ok(b) = Border::new() else { return };
    let c = cfg();
    if let Some(f) = pincel_vidro(e, &c) { let _ = b.SetBackground(&f); }
    if let Some(borda) = e.borda_original.clone().or_else(|| cor(0x40, 0xFF, 0xFF, 0xFF)) { let _ = b.SetBorderBrush(&borda); }
    let _ = b.SetBorderThickness(Thickness { Left: 1.0, Top: 1.0, Right: 1.0, Bottom: 1.0 });
    let _ = b.SetCornerRadius(CornerRadius { TopLeft: 12.0, TopRight: 12.0, BottomRight: 12.0, BottomLeft: 12.0 });
    if let Ok(fe) = b.cast::<FrameworkElement>() {
        let _ = fe.SetHorizontalAlignment(HorizontalAlignment::Left);
        let _ = fe.SetVerticalAlignment(VerticalAlignment::Stretch);
        let _ = Grid::SetColumn(&fe, 0);
        let _ = Grid::SetColumnSpan(&fe, 50);
    }
    if let Ok(ui) = b.cast::<UIElement>() {
        let _ = ui.SetIsHitTestVisible(false);
        if let Ok(painel) = raiz.cast::<Panel>() {
            if let Ok(filhos) = painel.Children() { let _ = filhos.InsertAt(0, &ui); }
        }
        e.pilula_visual = ElementCompositionPreview::GetElementVisual(&ui).ok();
    }
    // a pílula se alarga junto quando os ícones se afastam
    if let (Some(v), Some(m), Some(comp)) = (e.pilula_visual.clone(), mouse(), compositor()) {
        if let Some(a) = expressao(&comp, "Vector3(1 + 2 * m.afasta * m.ativo * m.liga * (m.max - 1) * m.w * 0.5 / Max(m.pw, 1), 1, 1)", &m, None) {
            let _ = v.StartAnimation(&h("Scale"), &a);
        }
    }
    e.pilula = Some(b);
    log("pilula criada");
    // avisa o vigia que as peças da barra foram reconhecidas
    let _ = std::fs::write(std::env::temp_dir().join("enhancer-barra.estado"), format!("ok {}", std::process::id()));
}

fn posicionar_pilula(e: &Estado, botoes: &[(UIElement, f64, f64)]) {
    let Some(p) = e.pilula.as_ref() else { return };
    let (Ok(pil_ui), Ok(fe)) = (p.cast::<UIElement>(), p.cast::<FrameworkElement>()) else { return };
    let Some(raiz) = e.raiz.as_ref().and_then(|r| r.cast::<UIElement>().ok()) else { return };
    // posição da raiz medida a partir da pílula (funciona em qualquer coluna da grade)
    let Ok(t) = raiz.TransformToVisual(&pil_ui) else { return };
    let Ok(o) = t.TransformPoint(Point { X: 0.0, Y: 0.0 }) else { return };
    let esq = botoes.first().unwrap().1 + o.X as f64;
    let ult = botoes.last().unwrap();
    let extra = if cfg().pilhas && !e.pilhas.is_empty() { PILHA_GAP + PILHA_PASSO + PILHA_LADO } else { 0.0 };
    let dir = ult.1 + ult.2 + o.X as f64 + extra;
    let margem = fe.Margin().map(|m| m.Left).unwrap_or(0.0);
    let pad = 6.0;
    let x = (margem + esq - pad).round();
    let w = (dir - esq + pad * 2.0).round();
    if (margem - x).abs() > 0.5 || (fe.Width().unwrap_or(-1.0) - w).abs() > 0.5 {
        let _ = fe.SetWidth(w);
        let _ = fe.SetMargin(Thickness { Left: x, Top: 4.0, Right: 0.0, Bottom: 4.0 });
    }
    if let Some(v) = &e.pilula_visual {
        let alt = fe.ActualHeight().unwrap_or(40.0) as f32;
        let _ = v.SetCenterPoint(Vector3 { x: w as f32 / 2.0, y: alt / 2.0, z: 0.0 });
    }
    if let Some(m) = mouse() { let _ = m.InsertScalar(&h("pw"), w as f32); }
}

// ---------- botão Iniciar abre o menu do Enhancer ----------
// Uma "capa" transparente fica por cima do botão Iniciar original (o logo do Windows continua o mesmo).
// Clique: avisa o menu novo. Botão direito: abre o menu de atalhos do Windows (Win+X), como sempre.
windows_core::link!("user32.dll" "system" fn PostMessageW(h: *mut c_void, m: u32, w: usize, l: isize) -> i32);
windows_core::link!("user32.dll" "system" fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize));
const WM_ENHANCER_MENU: u32 = 0x8045;
windows_core::link!("user32.dll" "system" fn AllowSetForegroundWindow(pid: u32) -> i32);
windows_core::link!("user32.dll" "system" fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32);

fn enviar_menu() -> bool {
    let titulo: Vec<u16> = "Enhancer WinOS - Menu Iniciar\0".encode_utf16().collect();
    let j = unsafe { FindWindowW(std::ptr::null(), titulo.as_ptr()) };
    if j.is_null() { return false; }
    // a barra recebeu o clique, então pode passar o foco para o menu (senão o Windows bloqueia o teclado nele)
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(j, &mut pid); AllowSetForegroundWindow(pid); }
    unsafe { PostMessageW(j, WM_ENHANCER_MENU, 0, 0) != 0 }
}

fn teclas(seq: &[(u8, bool)]) {
    for &(vk, desce) in seq { unsafe { keybd_event(vk, 0, if desce { 0 } else { 2 }, 0) } }
}

fn criar_capa_iniciar(e: &mut Estado) {
    if e.capa_iniciar.is_some() || e.botao_iniciar.is_none() { return; }
    let Some(raiz) = e.raiz.clone() else { return };
    let Ok(b) = Border::new() else { return };
    if let Some(f) = cor(0, 0, 0, 0) { let _ = b.SetBackground(&f); }  // transparente, mas recebe o clique
    if let Ok(fe) = b.cast::<FrameworkElement>() {
        let _ = fe.SetHorizontalAlignment(HorizontalAlignment::Left);
        let _ = fe.SetVerticalAlignment(VerticalAlignment::Top);
        let _ = fe.SetWidth(0.0);
        let _ = Grid::SetColumn(&fe, 0);
        let _ = Grid::SetColumnSpan(&fe, 50);
    }
    let Ok(ui) = b.cast::<UIElement>() else { return };
    let _ = ui.SetVisibility(if cfg().menu_iniciar { Visibility::Visible } else { Visibility::Collapsed });
    if let Ok(r) = ui.Tapped(|_s, _a| proteger(|| {
        // sem o menu do Enhancer aberto no PC: abre o Iniciar normal do Windows
        if !enviar_menu() { teclas(&[(0x5B, true), (0x5B, false)]); }
    })) { std::mem::forget(r); }
    if let Ok(r) = ui.RightTapped(|_s, _a| proteger(|| teclas(&[(0x5B, true), (0x58, true), (0x58, false), (0x5B, false)]))) { std::mem::forget(r); }
    if let Ok(painel) = raiz.cast::<Panel>() {
        if let Ok(filhos) = painel.Children() { let _ = filhos.Append(&ui); }
    }
    e.capa_iniciar = Some(b);
    log("capa do botao Iniciar criada");
}

fn posicionar_capa_iniciar(e: &Estado) {
    let (Some(capa), Some(botao)) = (e.capa_iniciar.as_ref(), e.botao_iniciar.as_ref()) else { return };
    let (Ok(cu), Ok(fe), Ok(bf)) = (capa.cast::<UIElement>(), capa.cast::<FrameworkElement>(), botao.cast::<FrameworkElement>()) else { return };
    let Ok(t) = botao.TransformToVisual(&cu) else { return };
    let Ok(o) = t.TransformPoint(Point { X: 0.0, Y: 0.0 }) else { return };
    let m = fe.Margin().unwrap_or_default();
    let (x, y) = ((m.Left + o.X as f64).round(), (m.Top + o.Y as f64).round());
    let (w, a) = (bf.ActualWidth().unwrap_or(0.0).round(), bf.ActualHeight().unwrap_or(0.0).round());
    if (m.Left - x).abs() > 0.5 || (m.Top - y).abs() > 0.5 || (fe.Width().unwrap_or(-1.0) - w).abs() > 0.5 || (fe.Height().unwrap_or(-1.0) - a).abs() > 0.5 {
        let _ = fe.SetWidth(w);
        let _ = fe.SetHeight(a);
        let _ = fe.SetMargin(Thickness { Left: x, Top: y, Right: 0.0, Bottom: 0.0 });
    }
}
// ---------- botão da bandeja (Wi-Fi/som/bateria) abre a Central do Enhancer ----------
const WM_ENHANCER_CENTRAL: u32 = 0x8046;
fn enviar_janela(titulo: &str, msg: u32) -> bool {
    let t: Vec<u16> = format!("{titulo}\0").encode_utf16().collect();
    let j = unsafe { FindWindowW(std::ptr::null(), t.as_ptr()) };
    if j.is_null() { return false; }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(j, &mut pid); AllowSetForegroundWindow(pid); }
    unsafe { PostMessageW(j, msg, 0, 0) != 0 }
}

const WM_ENHANCER_NOTIF: u32 = 0x8047;
// capa transparente por cima de um botão da bandeja: o clique abre a janela do Enhancer (ou, sem ela, o atalho do Windows)
fn criar_capa(botao: Option<UIElement>, janela: &'static str, msg: u32, tecla: u8) -> Option<Border> {
    let botao = botao?;
    // a capa entra na primeira grade acima do botão (fica por cima dele, sem mudar o layout)
    let Ok(mut atual) = botao.cast::<DependencyObject>() else { return None };
    let mut grade: Option<Grid> = None;
    for _ in 0..12 {
        let Ok(pai) = VisualTreeHelper::GetParent(&atual) else { break };
        if let Ok(g) = pai.cast::<Grid>() { grade = Some(g); break; }
        atual = pai;
    }
    let Some(grade) = grade else { log("capa: grade nao encontrada"); return None };
    let Ok(b) = Border::new() else { return None };
    if let Some(f) = cor(0, 0, 0, 0) { let _ = b.SetBackground(&f); }
    if let Ok(fe) = b.cast::<FrameworkElement>() {
        let _ = fe.SetHorizontalAlignment(HorizontalAlignment::Left);
        let _ = fe.SetVerticalAlignment(VerticalAlignment::Top);
        let _ = fe.SetWidth(0.0);
        let _ = Grid::SetColumn(&fe, 0);
        let _ = Grid::SetColumnSpan(&fe, 50);
        let _ = Grid::SetRow(&fe, 0);
        let _ = Grid::SetRowSpan(&fe, 50);
    }
    let Ok(ui) = b.cast::<UIElement>() else { return None };
    let _ = ui.SetVisibility(if cfg().central { Visibility::Visible } else { Visibility::Collapsed });
    if let Ok(r) = ui.Tapped(move |_s, _a| proteger(move || {
        // sem a central do Enhancer aberta no PC: abre a do Windows (Win+A)
        if !enviar_janela(janela, msg) { teclas(&[(0x5B, true), (tecla, true), (tecla, false), (0x5B, false)]); }
    })) { std::mem::forget(r); }
    if let Ok(painel) = grade.cast::<Panel>() {
        if let Ok(filhos) = painel.Children() { let _ = filhos.Append(&ui); }
    }
    log(&format!("capa criada: {janela}"));
    Some(b)
}

fn posicionar_capa(capa: Option<&Border>, botao: Option<&UIElement>) {
    let (Some(capa), Some(botao)) = (capa, botao) else { return };
    let (Ok(cu), Ok(fe), Ok(bf)) = (capa.cast::<UIElement>(), capa.cast::<FrameworkElement>(), botao.cast::<FrameworkElement>()) else { return };
    let Ok(t) = botao.TransformToVisual(&cu) else { return };
    let Ok(o) = t.TransformPoint(Point { X: 0.0, Y: 0.0 }) else { return };
    let m = fe.Margin().unwrap_or_default();
    let (x, y) = ((m.Left + o.X as f64).round(), (m.Top + o.Y as f64).round());
    let (w, a) = (bf.ActualWidth().unwrap_or(0.0).round(), bf.ActualHeight().unwrap_or(0.0).round());
    if (m.Left - x).abs() > 0.5 || (m.Top - y).abs() > 0.5 || (fe.Width().unwrap_or(-1.0) - w).abs() > 0.5 || (fe.Height().unwrap_or(-1.0) - a).abs() > 0.5 {
        let _ = fe.SetWidth(w);
        let _ = fe.SetHeight(a);
        let _ = fe.SetMargin(Thickness { Left: x, Top: y, Right: 0.0, Bottom: 0.0 });
    }
}

// ---------- Downloads e Lixeira no fim do Dock (como no Mac) ----------
const WM_ENHANCER_PILHA: u32 = 0x8048;
const PILHA_LADO: f64 = 34.0;
const PILHA_PASSO: f64 = 40.0;
const PILHA_GAP: f64 = 14.0;

fn enviar_pilha(qual: usize) -> bool {
    let t: Vec<u16> = "Enhancer WinOS - Pilha\0".encode_utf16().collect();
    let j = unsafe { FindWindowW(std::ptr::null(), t.as_ptr()) };
    if j.is_null() { return false; }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(j, &mut pid); AllowSetForegroundWindow(pid); }
    unsafe { PostMessageW(j, WM_ENHANCER_PILHA, qual, 0) != 0 }
}

fn gradiente(c1: u32, c2: u32) -> Option<Brush> {
    let g = LinearGradientBrush::new().ok()?;
    let _ = g.SetStartPoint(Point { X: 0.0, Y: 0.0 });
    let _ = g.SetEndPoint(Point { X: 0.0, Y: 1.0 });
    let paradas = g.GradientStops().ok()?;
    for (c, o) in [(c1, 0.0), (c2, 1.0)] {
        let s = GradientStop::new().ok()?;
        let _ = s.SetColor(Color { A: 255, R: (c >> 16) as u8, G: (c >> 8) as u8, B: c as u8 });
        let _ = s.SetOffset(o);
        let _ = paradas.Append(&s);
    }
    g.cast::<Brush>().ok()
}

fn texto(t: &str, tamanho: f64, icone: bool) -> Option<TextBlock> {
    let b = TextBlock::new().ok()?;
    let _ = b.SetText(&h(t));
    if icone { if let Ok(f) = FontFamily::CreateInstanceWithName(&h("Segoe Fluent Icons, Segoe MDL2 Assets")) { let _ = b.SetFontFamily(&f); } }
    let _ = b.SetFontSize(tamanho);
    if let Some(br) = cor(255, 255, 255, 255) { let _ = b.SetForeground(&br); }
    if let Ok(fe) = b.cast::<FrameworkElement>() {
        let _ = fe.SetHorizontalAlignment(HorizontalAlignment::Center);
        let _ = fe.SetVerticalAlignment(VerticalAlignment::Center);
    }
    Some(b)
}

fn criar_pilhas(e: &mut Estado) {
    if !e.pilhas.is_empty() { return; }
    let (Some(raiz), Some(comp), Some(m)) = (e.raiz.clone(), compositor(), mouse()) else { return };
    let Ok(painel) = raiz.cast::<Panel>() else { return };
    let Ok(filhos) = painel.Children() else { return };
    for (qual, glifo, c1, c2, dica) in [(0usize, "\u{E896}", 0x38bdf8u32, 0x0369a1u32, "Downloads"), (1, "\u{E74D}", 0x9ca3af, 0x4b5563, "Lixeira")] {
        let Ok(b) = Border::new() else { return };
        if let Some(f) = gradiente(c1, c2) { let _ = b.SetBackground(&f); }
        if let Some(borda) = cor(0x50, 0xFF, 0xFF, 0xFF) { let _ = b.SetBorderBrush(&borda); }
        let _ = b.SetBorderThickness(Thickness { Left: 0.0, Top: 1.0, Right: 0.0, Bottom: 0.0 });
        let _ = b.SetCornerRadius(CornerRadius { TopLeft: 9.0, TopRight: 9.0, BottomRight: 9.0, BottomLeft: 9.0 });
        if let Some(t) = texto(glifo, 17.0, true).and_then(|t| t.cast::<UIElement>().ok()) { let _ = b.SetChild(&t); }
        if let Ok(fe) = b.cast::<FrameworkElement>() {
            let _ = fe.SetHorizontalAlignment(HorizontalAlignment::Left);
            let _ = fe.SetVerticalAlignment(VerticalAlignment::Top);
            let _ = fe.SetWidth(PILHA_LADO);
            let _ = fe.SetHeight(PILHA_LADO);
            let _ = Grid::SetColumn(&fe, 0);
            let _ = Grid::SetColumnSpan(&fe, 50);
        }
        let Ok(ui) = b.cast::<UIElement>() else { return };
        let Ok(desloc) = TranslateTransform::new() else { return };
        if let Ok(tr) = desloc.cast::<Transform>() { let _ = ui.SetRenderTransform(&tr); }
        if let (Ok(d), Some(dc)) = (b.cast::<DependencyObject>(), texto(dica, 12.0, false).and_then(|t| t.cast::<IInspectable>().ok())) {
            let _ = ToolTipService::SetToolTip(&d, &dc);
        }
        if let Ok(r) = ui.Tapped(move |_s, _a| proteger(move || { let _ = enviar_pilha(qual); })) { std::mem::forget(r); }
        let _ = filhos.Append(&ui);
        // a lupa do Dock vale para eles também
        let _ = ElementCompositionPreview::SetIsTranslationEnabled(&ui, true);
        let Ok(visual) = ElementCompositionPreview::GetElementVisual(&ui) else { return };
        let Ok(props) = comp.CreatePropertySet() else { return };
        let _ = props.InsertScalar(&h("c"), 0.0);
        let _ = props.InsertScalar(&h("pulo"), 0.0);
        let _ = props.InsertScalar(&h("entrada"), 1.0);
        let _ = visual.SetCenterPoint(Vector3 { x: (PILHA_LADO / 2.0) as f32, y: PILHA_LADO as f32, z: 0.0 });
        let ic = Icone { visual, props, botao: ui.clone(), centro: 0.0 };
        animar_icone(&comp, &m, &ic);
        e.pilhas.push((b, ic, desloc));
    }
    log("Downloads e Lixeira criados no Dock");
}

fn posicionar_pilhas(e: &mut Estado, botoes: &[(UIElement, f64, f64)]) {
    let ligado = cfg().pilhas;
    let Some(raiz) = e.raiz.as_ref().and_then(|r| r.cast::<UIElement>().ok()) else { return };
    let alt = e.raiz.as_ref().and_then(|r| r.cast::<FrameworkElement>().ok()).and_then(|f| f.ActualHeight().ok()).unwrap_or(48.0);
    let Some(ult) = botoes.last() else { return };
    for (i, (b, ic, desloc)) in e.pilhas.iter_mut().enumerate() {
        let Ok(u) = b.cast::<UIElement>() else { continue };
        let vis = if ligado { Visibility::Visible } else { Visibility::Collapsed };
        if u.Visibility().map(|v| v != vis).unwrap_or(true) { let _ = u.SetVisibility(vis); }
        if !ligado { continue; }
        // onde a peça está agora na barra (já com o deslocamento atual) -> origem dela no layout
        let Ok(t) = u.TransformToVisual(&raiz) else { continue };
        let Ok(p) = t.TransformPoint(Point { X: 0.0, Y: 0.0 }) else { continue };
        let (dx, dy) = (desloc.X().unwrap_or(0.0), desloc.Y().unwrap_or(0.0));
        let (ox, oy) = (p.X as f64 - dx, p.Y as f64 - dy);
        let pos = ult.1 + ult.2 + PILHA_GAP + i as f64 * PILHA_PASSO;
        let (x, y) = ((pos - ox).round(), ((alt - PILHA_LADO) / 2.0 - oy).round());
        // deslocamento visual (RenderTransform) não muda o tamanho de nada: a barra não precisa se redesenhar
        if (dx - x).abs() > 0.5 { let _ = desloc.SetX(x); }
        if (dy - y).abs() > 0.5 { let _ = desloc.SetY(y); }
        let centro = (pos + PILHA_LADO / 2.0) as f32;
        if (ic.centro - centro).abs() > 0.5 { ic.centro = centro; let _ = ic.props.InsertScalar(&h("c"), centro); }
    }
}

// ---------- opções que mostram/escondem peças ----------
fn deve_esconder(c: &Config, motivo: &str) -> bool {
    match motivo { "pesquisa" => c.esconder_pesquisa, "visao" => c.esconder_visao_tarefas, "widgets" => c.esconder_widgets, _ => false }
}

fn aplicar_opcoes(e: &mut Estado) {
    let c = cfg();
    for (motivo, el) in &e.ocultaveis {
        let _ = el.SetVisibility(if deve_esconder(&c, motivo) { Visibility::Collapsed } else { Visibility::Visible });
    }
    for ind in &e.indicadores { let _ = ind.SetMaxWidth(if c.ponto_discreto { 8.0 } else { f64::INFINITY }); }
    if let (Some(p), Some(f)) = (e.pilula.clone(), pincel_vidro(e, &c)) { let _ = p.SetBackground(&f); }
    if let Some(capa) = e.capa_iniciar.as_ref().and_then(|b| b.cast::<UIElement>().ok()) {
        let _ = capa.SetVisibility(if c.menu_iniciar { Visibility::Visible } else { Visibility::Collapsed });
    }
    for capa in [e.capa_central.as_ref(), e.capa_notif.as_ref()].into_iter().flatten().filter_map(|b| b.cast::<UIElement>().ok()) {
        let _ = capa.SetVisibility(if c.central { Visibility::Visible } else { Visibility::Collapsed });
    }
}

// ---------- leitor do mouse e da configuração (linha separada) ----------
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ret { l: i32, t: i32, r: i32, b: i32 }
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Pt { x: i32, y: i32 }
#[repr(C)]
struct DadosBarra { cb: u32, hwnd: *mut c_void, msg: u32, borda: u32, rc: Ret, lparam: isize }
windows_core::link!("user32.dll" "system" fn GetWindowRect(h: *mut c_void, r: *mut Ret) -> i32);
windows_core::link!("user32.dll" "system" fn GetDpiForWindow(h: *mut c_void) -> u32);
windows_core::link!("user32.dll" "system" fn FindWindowW(c: *const u16, t: *const u16) -> *mut c_void);
windows_core::link!("user32.dll" "system" fn GetCursorPos(p: *mut Pt) -> i32);
windows_core::link!("user32.dll" "system" fn GetAsyncKeyState(k: i32) -> i16);
windows_core::link!("shell32.dll" "system" fn SHAppBarMessage(m: u32, d: *mut DadosBarra) -> usize);

fn no_despachante<F: Fn() + Send + Sync + 'static>(f: F, pendente: Option<&'static AtomicBool>) {
    let soltar = move || if let Some(p) = pendente { p.store(false, Ordering::Release) };
    let Some(d) = DESPACHANTE.lock().ok().and_then(|d| d.clone()) else { soltar(); return };
    let hnd = DispatchedHandler::new(move || { proteger(&f); soltar(); Ok(()) });
    if d.RunAsync(CoreDispatcherPriority::High, &hnd).is_err() { soltar(); }
}

fn auto_esconder(barra: *mut c_void, sim: bool) {
    let mut d = DadosBarra { cb: std::mem::size_of::<DadosBarra>() as u32, hwnd: barra, msg: 0, borda: 0, rc: Ret::default(), lparam: if sim { 1 } else { 2 } };
    unsafe { SHAppBarMessage(10, &mut d) }; // ABM_SETSTATE
}

fn iniciar_leitor_mouse() {
    std::thread::spawn(|| proteger(|| {
        let classe: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
        let caminho = pasta_config();
        let mut ultima_mod = std::fs::metadata(&caminho).and_then(|m| m.modified()).ok();
        let mut dentro_antes = false;
        let mut ultimo_x = f32::MIN;
        let mut botao_antes = false;
        let mut voltas = 0u32;
        let mut auto_antes: Option<bool> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(8));
            voltas = voltas.wrapping_add(1);
            let barra = unsafe { FindWindowW(classe.as_ptr(), std::ptr::null()) };
            if barra.is_null() { continue; }
            if auto_antes.is_none() { let a = cfg().auto_esconder; if a { auto_esconder(barra, true); } auto_antes = Some(a); }
            // configuração mudou? (verifica 1x por segundo)
            if voltas % 120 == 0 {
                if !CONFERIR_PENDENTE.swap(true, Ordering::AcqRel) {
                    no_despachante(|| ESTADO.with(|st| { if let Ok(mut e) = st.try_borrow_mut() { conferir_barra(&mut e) } }), Some(&CONFERIR_PENDENTE));
                }
                let md = std::fs::metadata(&caminho).and_then(|m| m.modified()).ok();
                if md != ultima_mod {
                    ultima_mod = md;
                    let c = ler_config();
                    *CONFIG.lock().unwrap() = Some(c.clone());
                    if let Some(ms) = mouse() {
                        let _ = ms.InsertScalar(&h("max"), c.lupa_max);
                        let _ = ms.InsertScalar(&h("raio"), c.lupa_raio);
                        let _ = ms.InsertScalar(&h("afasta"), if c.afastar { 1.0 } else { 0.0 });
                        let _ = ms.InsertScalar(&h("sobe"), c.subir);
                        let _ = ms.InsertScalar(&h("liga"), if c.lupa { 1.0 } else { 0.0 });
                        let _ = ms.InsertScalar(&h("base"), c.icone_tamanho.clamp(0.8, 1.35));
                    }
                    if auto_antes != Some(c.auto_esconder) { auto_esconder(barra, c.auto_esconder); auto_antes = Some(c.auto_esconder); }
                    no_despachante(|| ESTADO.with(|st| { if let Ok(mut e) = st.try_borrow_mut() { aplicar_opcoes(&mut e) } }), None);
                    log("configuracao aplicada");
                }
            }
            let Some(m) = mouse() else { continue };
            let mut r = Ret::default();
            let mut p = Pt::default();
            unsafe { GetWindowRect(barra, &mut r); GetCursorPos(&mut p); }
            let dentro = p.x >= r.l && p.x < r.r && p.y >= r.t - 4 && p.y < r.b && r.b - r.t > 8;
            let escala = unsafe { GetDpiForWindow(barra) }.max(96) as f32 / 96.0;
            let x = (p.x - r.l) as f32 / escala;
            if dentro {
                if (x - ultimo_x).abs() > 0.1 { let _ = m.InsertScalar(&h("x"), x); ultimo_x = x; }
                if !dentro_antes { animar_valor(&m, "ativo", &[(1.0, 1.0)], 180, false); }
            } else if dentro_antes {
                animar_valor(&m, "ativo", &[(1.0, 0.0)], 420, true);
            }
            dentro_antes = dentro;
            // clique: o ícone "pula" se o app ainda não estava aberto
            let botao = unsafe { GetAsyncKeyState(1) } as u16 & 0x8000 != 0;
            if dentro && botao_antes && !botao && !CLIQUE_PENDENTE.swap(true, Ordering::AcqRel) {
                no_despachante(move || ESTADO.with(|st| { if let Ok(e) = st.try_borrow() { pular(&e, x) } }), Some(&CLIQUE_PENDENTE));
            }
            botao_antes = botao;
        }
    }));
}

fn app_aberto(botao: &UIElement) -> bool {
    let Ok(o) = botao.cast::<DependencyObject>() else { return true };
    match achar_por_nome(&o, "RunningIndicator", 0) {
        Some(ind) => {
            let u = ind.cast::<UIElement>().ok();
            let vis = u.as_ref().and_then(|u| u.Visibility().ok()).map(|v| v == Visibility::Visible).unwrap_or(false);
            let op = u.as_ref().and_then(|u| u.Opacity().ok()).unwrap_or(0.0);
            vis && op > 0.01 && ind.ActualWidth().unwrap_or(0.0) > 0.5
        }
        None => false,
    }
}

fn pular(e: &Estado, x: f32) {
    if !cfg().pulo { return; }
    let alvo = e.icones.values().filter(|i| (i.centro - x).abs() < 22.0)
        .min_by(|a, b| (a.centro - x).abs().partial_cmp(&(b.centro - x).abs()).unwrap_or(std::cmp::Ordering::Equal));
    let Some(ic) = alvo else { return };
    if app_aberto(&ic.botao) { return; }
    // três pulinhos, cada um menor
    animar_valor(&ic.props, "pulo", &[(0.0, 0.0), (0.14, 9.0), (0.30, 0.0), (0.46, 6.0), (0.62, 0.0), (0.78, 3.0), (1.0, 0.0)], 1300, false);
}

// ---------- cada peça nova que aparece na barra ----------
fn ao_mudar_arvore(rel: &ParentChildRelation, el: &VisualElement, tipo_mut: VisualMutationType) {
    if tipo_mut != Add { return; }
    let tipo = String::from_utf16_lossy(&el.Type);
    let nome = String::from_utf16_lossy(&el.Name);
    ESTADO.with(|st| {
        let Ok(mut e) = st.try_borrow_mut() else { return };
        if e.inicio.is_none() { e.inicio = Some(Instant::now()); }
        let tipo_pai = e.tipos.get(&rel.Parent).map(|t| t.0.clone()).unwrap_or_default();
        e.tipos.insert(el.Handle, (tipo.clone(), nome.clone(), rel.Parent));
        let Some(d) = diag() else { return };
        let obj = || unsafe { d.GetIInspectableFromHandle(el.Handle) }.ok();
        let ui = || obj().and_then(|o| o.cast::<UIElement>().ok());
        let mut novo_ocultavel = None;

        // Fundo da barra: guarda o material original do Windows e deixa a faixa invisível
        if tipo == "Windows.UI.Xaml.Shapes.Rectangle" && (nome == "BackgroundFill" || nome == "BackgroundStroke") {
            if let Some(o) = obj() {
                if let Ok(sh) = o.cast::<Shape>() {
                    if nome == "BackgroundFill" { e.fundo_original = sh.Fill().ok(); } else { e.borda_original = sh.Fill().ok(); }
                }
                if let Ok(u) = o.cast::<UIElement>() { let _ = u.SetOpacity(0.0); }
            }
            if let (Some(p), Some(f)) = (e.pilula.clone(), pincel_vidro(&e, &cfg())) { let _ = p.SetBackground(&f); }
        }
        // Peças que o usuário pode esconder
        if tipo == "Taskbar.SearchBoxButton" || tipo == "Taskbar.TaskbarExtensionElement" {
            if let Some(u) = ui() { novo_ocultavel = Some(("pesquisa", u)); }
        }
        if tipo == "Taskbar.AugmentedEntryPointButton" {
            if let Some(u) = ui() { novo_ocultavel = Some(("widgets", u)); }
        }
        if nome == "ControlCenterButton" && e.botao_central.is_none() {
            log(&format!("botao da central: {tipo}"));
            e.botao_central = ui();
        }
        if nome == "NotificationCenterButton" && e.botao_notif.is_none() {
            log(&format!("botao das notificacoes: {tipo}"));
            e.botao_notif = ui();
        }
        if tipo == "Taskbar.ExperienceToggleButton" {
            if let Some(o) = obj() {
                let id = o.cast::<DependencyObject>().ok().and_then(|d| AutomationProperties::GetAutomationId(&d).ok()).map(|h| String::from_utf16_lossy(&h)).unwrap_or_default();
                log(&format!("botao de sistema: {id}"));
                if id == "StartButton" { e.botao_iniciar = o.cast::<UIElement>().ok(); }
                let motivo = if id.contains("TaskView") { "visao" } else if id.contains("Widget") { "widgets" } else { "" };
                if !motivo.is_empty() { if let Ok(u) = o.cast::<UIElement>() { novo_ocultavel = Some((motivo, u)); } }
            }
        }
        if let Some((motivo, u)) = novo_ocultavel {
            if deve_esconder(&cfg(), motivo) { let _ = u.SetVisibility(Visibility::Collapsed); }
            e.ocultaveis.push((motivo.to_string(), u));
        }
        // App novo aberto: marca para animar a entrada
        if tipo == "Taskbar.TaskListButton" && e.inicio.map(|i| i.elapsed().as_secs() > 4).unwrap_or(false) {
            if let Some(u) = ui() { e.novos.insert(chave(&u)); }
        }
        // Grade principal e área dos ícones
        if nome == "RootGrid" && tipo_pai == "Taskbar.TaskbarFrame" {
            e.cand_raiz.push(el.Handle);
            if e.raiz.is_none() { e.raiz = obj().and_then(|o| o.cast::<Grid>().ok()); }
        }
        if nome == "TaskbarFrameRepeater" {
            e.cand_rep.push(el.Handle);
            if e.repetidor.is_none() { if let Some(r) = obj().and_then(|o| o.cast::<FrameworkElement>().ok()) { ligar_repetidor(&mut e, r); } }
        }
        if e.raiz.is_some() && e.repetidor.is_some() {
            preparar_composicao(&mut e);
            criar_pilula(&mut e);
        }
    });
}

fn ligar_repetidor(e: &mut Estado, r: FrameworkElement) {
    if let Ok(rv) = r.LayoutUpdated(|_s, _a| { proteger(|| ESTADO.with(|st| { if let Ok(mut e) = st.try_borrow_mut() { atualizar_layout(&mut e) } })); }) {
        std::mem::forget(rv);
    }
    e.repetidor = Some(r);
}

fn carregado(o: &Option<impl Interface>) -> bool {
    o.as_ref().and_then(|x| x.cast::<FrameworkElement>().ok()).and_then(|f| f.IsLoaded().ok()).unwrap_or(false)
}

fn dentro_de(filho: &DependencyObject, pai: usize) -> bool {
    let mut atual = filho.clone();
    for _ in 0..40 {
        let Ok(p) = VisualTreeHelper::GetParent(&atual) else { return false };
        if chave(&p) == pai { return true; }
        atual = p;
    }
    false
}

// O Windows às vezes monta a barra de novo dentro do mesmo Explorer (ao trocar tema, cor de destaque,
// plano de fundo, resolução ou ao abrir as Configurações). Aí a pílula e as capas ficavam presas na barra
// antiga e o visual sumia. Aqui conferimos 1x por segundo e, se a barra mudou, refazemos tudo na nova.
fn conferir_barra(e: &mut Estado) {
    if e.raiz.is_some() && carregado(&e.raiz) && carregado(&e.repetidor) { return; }
    let Some(d) = diag() else { return };
    let pega = |hd: u64| unsafe { d.GetIInspectableFromHandle(hd) }.ok();
    let nova_raiz = e.cand_raiz.iter().rev().filter_map(|&hd| pega(hd).and_then(|o| o.cast::<Grid>().ok()))
        .find(|g| g.cast::<FrameworkElement>().and_then(|f| f.IsLoaded()).unwrap_or(false));
    let Some(nova_raiz) = nova_raiz else { return };
    let kr = chave(&nova_raiz);
    let novo_rep = e.cand_rep.iter().rev().filter_map(|&hd| pega(hd).and_then(|o| o.cast::<FrameworkElement>().ok()))
        .find(|r| r.IsLoaded().unwrap_or(false) && r.cast::<DependencyObject>().map(|o| dentro_de(&o, kr)).unwrap_or(false));
    let Some(novo_rep) = novo_rep else { return };
    if e.raiz.as_ref().map(chave) == Some(kr) && e.repetidor.as_ref().map(chave) == Some(chave(&novo_rep)) { return; }
    log("barra recriada pelo Windows: reaplicando o visual");
    // tira a pílula da barra antiga (se ela ainda existir)
    if let (Some(p), Some(r)) = (e.pilula.as_ref().and_then(|p| p.cast::<UIElement>().ok()), e.raiz.as_ref().and_then(|r| r.cast::<Panel>().ok())) {
        if let Ok(filhos) = r.Children() { let mut i = 0u32; if filhos.IndexOf(&p, &mut i).unwrap_or(false) { let _ = filhos.RemoveAt(i); } }
    }
    // só guarda o que ainda está vivo
    let vivos = |v: &mut Vec<u64>| v.retain(|&hd| pega(hd).and_then(|o| o.cast::<FrameworkElement>().ok()).map(|f| f.IsLoaded().unwrap_or(false)).unwrap_or(false));
    vivos(&mut e.cand_raiz); vivos(&mut e.cand_rep);
    e.raiz = Some(nova_raiz);
    e.pilula = None; e.pilula_visual = None;
    e.icones.clear(); e.indicadores.clear();
    e.capa_iniciar = None; e.capa_central = None; e.capa_notif = None;
    e.pilhas.clear();
    if !carregado(&e.botao_central) { e.botao_central = None; }
    if !carregado(&e.botao_notif) { e.botao_notif = None; }
    e.ocultaveis.retain(|(_, u)| u.cast::<FrameworkElement>().and_then(|f| f.IsLoaded()).unwrap_or(false));
    ligar_repetidor(e, novo_rep);
    // procura de novo os botões que a barra nova trouxe
    let handles: Vec<(u64, String, String)> = e.tipos.iter().map(|(k, v)| (*k, v.0.clone(), v.1.clone())).collect();
    for (hd, tipo, nome) in handles {
        let Some(o) = pega(hd) else { continue };
        let Ok(fe) = o.cast::<FrameworkElement>() else { continue };
        if !fe.IsLoaded().unwrap_or(false) { continue; }
        if nome == "ControlCenterButton" && e.botao_central.is_none() { e.botao_central = o.cast::<UIElement>().ok(); }
        if nome == "NotificationCenterButton" && e.botao_notif.is_none() { e.botao_notif = o.cast::<UIElement>().ok(); }
        if tipo == "Taskbar.ExperienceToggleButton" {
            let id = o.cast::<DependencyObject>().ok().and_then(|d| AutomationProperties::GetAutomationId(&d).ok()).map(|h| String::from_utf16_lossy(&h)).unwrap_or_default();
            if id == "StartButton" { e.botao_iniciar = o.cast::<UIElement>().ok(); }
        }
        if nome == "BackgroundFill" || nome == "BackgroundStroke" {
            if let Ok(u) = o.cast::<UIElement>() { let _ = u.SetOpacity(0.0); }
        }
    }
    if let Some(dp) = e.raiz.as_ref().and_then(|r| r.cast::<DependencyObject>().ok()).and_then(|d| d.Dispatcher().ok()) { *DESPACHANTE.lock().unwrap() = Some(dp); }
    criar_pilula(e);
    aplicar_opcoes(e);
    atualizar_layout(e);
}

// ---------- objeto COM que o Windows carrega (TAP) ----------
#[implement(IObjectWithSite, IVisualTreeServiceCallback2)]
struct Tap;

impl IObjectWithSite_Impl for Tap_Impl {
    fn SetSite(&self, site: Ref<'_, IUnknown>) -> HRESULT { let _ = self.ligar(site.as_ref()); HRESULT(0) }
    fn GetSite(&self, _riid: *const GUID, _ppv: *mut *mut c_void) -> windows_core::Result<()> { Err(windows_core::Error::from_hresult(HRESULT(0x80004005u32 as i32))) }
}
impl Tap_Impl {
    fn ligar(&self, site: Option<&IUnknown>) -> windows_core::Result<()> {
        let Some(site) = site else { return Ok(()) };
        if ATIVO.swap(true, Ordering::AcqRel) { log("ja ativo, ignorando nova injecao"); return Ok(()); }
        *CONFIG.lock().unwrap() = Some(ler_config());
        let Ok(d) = site.cast::<IXamlDiagnostics>() else { log("sem IXamlDiagnostics"); return Ok(()) };
        let Ok(vts) = d.cast::<IVisualTreeService3>() else { log("sem IVisualTreeService3"); return Ok(()) };
        DIAG.store(d.into_raw() as usize, Ordering::Release);
        let cb2: IVisualTreeServiceCallback2 = self.to_interface();
        let Ok(cb) = cb2.cast::<IVisualTreeServiceCallback>() else { return Ok(()) };
        let cb_raw = cb.into_raw() as usize;
        let vts_raw = vts.into_raw() as usize;
        log(&format!("conectado a barra; config: {}", pasta_config().display()));
        std::thread::spawn(move || proteger(|| unsafe {
            let vts = IVisualTreeService3::from_raw(vts_raw as *mut c_void);
            let cb = IVisualTreeServiceCallback::from_raw(cb_raw as *mut c_void);
            let r = vts.AdviseVisualTreeChange(&cb);
            log(&format!("AdviseVisualTreeChange: {:?}", r));
        }));
        Ok(())
    }
}

impl IVisualTreeServiceCallback_Impl for Tap_Impl {
    fn OnVisualTreeChange(&self, rel: &ParentChildRelation, el: &VisualElement, m: VisualMutationType) -> HRESULT {
        proteger(|| ao_mudar_arvore(rel, el, m));
        HRESULT(0)
    }
}

impl IVisualTreeServiceCallback2_Impl for Tap_Impl {
    fn OnElementStateChanged(&self, _el: u64, _s: VisualElementState, _c: &windows_core::PCWSTR) -> HRESULT { HRESULT(0) }
}

#[implement(IClassFactory)]
struct Fabrica;

impl IClassFactory_Impl for Fabrica_Impl {
    fn CreateInstance(&self, fora: Ref<'_, IUnknown>, riid: *const GUID, ppv: *mut *mut c_void) -> windows_core::Result<()> {
        if !fora.is_null() { return Err(windows_core::Error::from_hresult(HRESULT(0x80040110u32 as i32))); }
        let tap: IUnknown = Tap.into();
        unsafe { tap.query(riid, ppv).ok() }
    }
    fn LockServer(&self, _f: BOOL) -> HRESULT { HRESULT(0) }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    if clsid.is_null() || *clsid != CLSID_ENHANCER { return HRESULT(0x80040111u32 as i32); }
    let f: IUnknown = Fabrica.into();
    f.query(riid, ppv)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT { HRESULT(1) }
