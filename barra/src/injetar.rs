// Enhancer WinOS - carrega o módulo de personalização dentro da barra de tarefas (explorer.exe)
// Usa a API oficial de diagnóstico XAML do Windows (InitializeXamlDiagnosticsEx).
//
//   enhancer-barra.exe <dll>    carrega uma vez e sai
//   enhancer-barra.exe --vigiar fica rodando (inicia com o Windows): recarrega quando a barra reinicia
//                               e se desliga sozinho se a barra travar ou se o Windows mudar a barra.
#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows_core::{GUID, HRESULT, HSTRING, PCWSTR};

windows_core::link!("user32.dll" "system" fn FindWindowW(c: PCWSTR, t: PCWSTR) -> *mut c_void);
windows_core::link!("user32.dll" "system" fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32);
windows_core::link!("kernel32.dll" "system" fn CreateMutexW(a: *const c_void, dono: i32, nome: PCWSTR) -> *mut c_void);
windows_core::link!("kernel32.dll" "system" fn GetLastError() -> u32);
windows_core::link!("kernel32.dll" "system" fn OpenProcess(acesso: u32, herdar: i32, pid: u32) -> *mut c_void);
windows_core::link!("kernel32.dll" "system" fn GetExitCodeProcess(h: *mut c_void, codigo: *mut u32) -> i32);
windows_core::link!("kernel32.dll" "system" fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32);
windows_core::link!("kernel32.dll" "system" fn CloseHandle(h: *mut c_void) -> i32);

/// Fica com um "atalho" para o processo da barra, para saber depois COMO ele terminou.
fn abrir_processo(pid: u32) -> usize {
    // SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION
    unsafe { OpenProcess(0x0010_0000 | 0x1000, 0, pid) as usize }
}
/// Queda de verdade = o Windows encerrou o Explorer por erro (código 0xC0000005, 0xC0000409...).
/// Reinícios de propósito (assistente, tema, otimizações, Gerenciador de Tarefas) saem com 0, 1 ou 0xFFFFFFFF e não contam.
fn foi_queda(h: usize) -> bool {
    if h == 0 { return false; }
    let h = h as *mut c_void;
    let mut codigo = 0u32;
    // o relatório de erro do Windows segura o processo caído alguns segundos: espera bem mais
    let ok = unsafe { WaitForSingleObject(h, 15000) == 0 && GetExitCodeProcess(h, &mut codigo) != 0 };
    unsafe { CloseHandle(h); }
    // só é "reinício normal" o fechamento limpo ou forçado (0, 1, -1); qualquer outra coisa (ou sem resposta) conta como queda
    !(ok && matches!(codigo, 0 | 1 | 0xFFFF_FFFF))
}
windows_core::link!("windows.ui.xaml.dll" "system" fn InitializeXamlDiagnosticsEx(
    endpoint: PCWSTR, pid: u32, diag_dll: PCWSTR, tap_dll: PCWSTR, clsid: GUID, init: PCWSTR) -> HRESULT);

const CLSID_ENHANCER: GUID = GUID::from_u128(0x5e7a1c0d_8b2f_4d6e_9a31_c0ffee0a11ce);

fn pid_barra() -> Option<u32> {
    let classe = HSTRING::from("Shell_TrayWnd");
    let h = unsafe { FindWindowW(PCWSTR(classe.as_ptr()), PCWSTR::null()) };
    if h.is_null() { return None; }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    (pid != 0).then_some(pid)
}

fn esperar_barra(max: Duration) -> Option<u32> {
    let t = Instant::now();
    while t.elapsed() < max {
        if let Some(p) = pid_barra() { return Some(p); }
        std::thread::sleep(Duration::from_millis(500));
    }
    None
}

fn injetar(pid: u32, dll: &Path) -> HRESULT {
    let dll = HSTRING::from(dll.as_os_str());
    let vazio = HSTRING::from("");
    let mut ultimo = HRESULT(0);
    // Tenta alguns nomes de conexão (um pode estar ocupado por outra ferramenta)
    for i in 1..=60 {
        let conexao = HSTRING::from(format!("VisualDiagConnection{}", (i - 1) % 10 + 1));
        let r = unsafe {
            InitializeXamlDiagnosticsEx(PCWSTR(conexao.as_ptr()), pid, PCWSTR(vazio.as_ptr()), PCWSTR(dll.as_ptr()), CLSID_ENHANCER, PCWSTR::null())
        };
        if r.is_ok() { return r; }
        ultimo = r;
        if r.0 != 0x80070490u32 as i32 && r.0 != 0x800700B7u32 as i32 { break; }
        std::thread::sleep(Duration::from_millis(500));
    }
    ultimo
}

/// A versão mais nova do módulo na pasta do programa
fn dll_mais_nova(pasta: &Path) -> Option<PathBuf> {
    std::fs::read_dir(pasta).ok()?
        .filter_map(|e| e.ok())
        .filter(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); n.starts_with("enhancer_barra") && n.ends_with(".dll") })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

fn registrar(raiz: &Path, msg: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(raiz.join("config"));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(raiz.join("config").join("vigia.log")) {
        let _ = writeln!(f, "{:?} {msg}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    }
}

fn estado_ok(pid: u32) -> bool {
    std::fs::read_to_string(std::env::temp_dir().join("enhancer-barra.estado")).map(|t| t.trim() == format!("ok {pid}")).unwrap_or(false)
}

// ---------- tecla Windows abre o menu do Enhancer ----------
// Só a tecla Windows sozinha (apertar e soltar). Atalhos como Win+E, Win+D continuam normais.
use std::sync::atomic::{AtomicBool, Ordering};
static WIN_APERTADA: AtomicBool = AtomicBool::new(false);
static WIN_SOZINHA: AtomicBool = AtomicBool::new(false);
static MENU_LIGADO: AtomicBool = AtomicBool::new(true);
static CENTRAL_LIGADA: AtomicBool = AtomicBool::new(true);
static ENGOLIU_A: AtomicBool = AtomicBool::new(false); // Win+A foi para a central: o Win solto não pode abrir o Iniciar

#[repr(C)]
struct Tecla { vk: u32, scan: u32, flags: u32, tempo: u32, extra: usize }
#[repr(C)]
struct Msg { h: *mut c_void, m: u32, w: usize, l: isize, t: u32, x: i32, y: i32, priv_: u32 }
windows_core::link!("user32.dll" "system" fn SetWindowsHookExW(id: i32, f: extern "system" fn(i32, usize, isize) -> isize, m: *mut c_void, t: u32) -> *mut c_void);
windows_core::link!("user32.dll" "system" fn CallNextHookEx(h: *mut c_void, c: i32, w: usize, l: isize) -> isize);
windows_core::link!("user32.dll" "system" fn GetMessageW(m: *mut Msg, h: *mut c_void, a: u32, b: u32) -> i32);
windows_core::link!("user32.dll" "system" fn PostMessageW(h: *mut c_void, m: u32, w: usize, l: isize) -> i32);
windows_core::link!("user32.dll" "system" fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize));
windows_core::link!("user32.dll" "system" fn AllowSetForegroundWindow(pid: u32) -> i32);
windows_core::link!("kernel32.dll" "system" fn GetModuleHandleW(n: PCWSTR) -> *mut c_void);

fn janela_central() -> *mut c_void {
    let t = HSTRING::from("Enhancer WinOS - Central");
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(t.as_ptr())) }
}

fn janela_notificacoes() -> *mut c_void {
    let t = HSTRING::from("Enhancer WinOS - Notificações");
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(t.as_ptr())) }
}

fn janela_menu() -> *mut c_void {
    let t = HSTRING::from("Enhancer WinOS - Menu Iniciar");
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(t.as_ptr())) }
}

extern "system" fn gancho_teclado(codigo: i32, w: usize, l: isize) -> isize {
    if codigo == 0 {
        let k = unsafe { &*(l as *const Tecla) };
        if k.flags & 0x10 == 0 {  // ignora teclas simuladas (inclusive as nossas)
            let win = k.vk == 0x5B || k.vk == 0x5C;
            let desce = w == 0x100 || w == 0x104;
            let sobe = w == 0x101 || w == 0x105;
            if win && desce {
                if !WIN_APERTADA.swap(true, Ordering::AcqRel) { WIN_SOZINHA.store(true, Ordering::Release); }
            } else if (k.vk == 0x41 || k.vk == 0x4E) && WIN_APERTADA.load(Ordering::Acquire) && CENTRAL_LIGADA.load(Ordering::Acquire) && (desce || ENGOLIU_A.load(Ordering::Acquire))
                && !(if k.vk == 0x41 { janela_central() } else { janela_notificacoes() }).is_null() {
                // Win+A: Central do Enhancer · Win+N: Central de notificações do Enhancer
                WIN_SOZINHA.store(false, Ordering::Release);
                if desce && !ENGOLIU_A.swap(true, Ordering::AcqRel) {
                    let (j, msg) = if k.vk == 0x41 { (janela_central(), 0x8046) } else { (janela_notificacoes(), 0x8047) };
                    unsafe { let mut pid = 0u32; GetWindowThreadProcessId(j, &mut pid); AllowSetForegroundWindow(pid); PostMessageW(j, msg, 0, 0); }
                }
                return 1;
            } else if desce && WIN_APERTADA.load(Ordering::Acquire) {
                WIN_SOZINHA.store(false, Ordering::Release);
            } else if win && sobe {
                WIN_APERTADA.store(false, Ordering::Release);
                if ENGOLIU_A.swap(false, Ordering::AcqRel) {
                    // o Windows só viu o Win: uma tecla vazia impede o Iniciar de abrir
                    unsafe { keybd_event(0xE8, 0, 0, 0); keybd_event(0xE8, 0, 2, 0); keybd_event(k.vk as u8, 0, 2, 0); }
                    WIN_SOZINHA.store(false, Ordering::Release);
                    return 1;
                }
                if WIN_SOZINHA.swap(false, Ordering::AcqRel) && MENU_LIGADO.load(Ordering::Acquire) {
                    let j = janela_menu();
                    if !j.is_null() {
                        // uma tecla "vazia" antes de soltar o Windows faz o Iniciar original não abrir
                        unsafe {
                            keybd_event(0xE8, 0, 0, 0); keybd_event(0xE8, 0, 2, 0);
                            keybd_event(k.vk as u8, 0, 2, 0);
                            let mut pid = 0u32; GetWindowThreadProcessId(j, &mut pid); AllowSetForegroundWindow(pid);
                            PostMessageW(j, 0x8045, 0, 0);
                        }
                        return 1;
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), codigo, w, l) }
}

// ---------- clique na barra de cima do Enhancer ----------
// A barra de cima é uma janela transparente do app; às vezes ela para de receber o mouse do Windows.
// O vigia vê o clique direto e avisa o app, que aperta o botão que está ali (o app ignora clique repetido).
#[repr(C)]
struct Mouse { x: i32, y: i32, dados: u32, flags: u32, tempo: u32, extra: usize }
#[repr(C)]
#[derive(Default)]
struct Ret { l: i32, t: i32, r: i32, b: i32 }
windows_core::link!("user32.dll" "system" fn GetWindowRect(h: *mut c_void, r: *mut Ret) -> i32);
windows_core::link!("user32.dll" "system" fn GetDpiForWindow(h: *mut c_void) -> u32);
windows_core::link!("user32.dll" "system" fn IsWindowVisible(h: *mut c_void) -> i32);
windows_core::link!("user32.dll" "system" fn SetProcessDpiAwarenessContext(c: isize) -> i32);
#[repr(C)]
struct Ponto { x: i32, y: i32 }
windows_core::link!("user32.dll" "system" fn WindowFromPoint(p: Ponto) -> *mut c_void);
windows_core::link!("user32.dll" "system" fn GetAncestor(h: *mut c_void, f: u32) -> *mut c_void);
const WM_TOPO: u32 = 0x8049;

extern "system" fn gancho_mouse(codigo: i32, w: usize, l: isize) -> isize {
    if codigo == 0 && w == 0x202 {   // WM_LBUTTONUP
        let m = unsafe { &*(l as *const Mouse) };
        let t = HSTRING::from("Enhancer WinOS - Topo");
        let j = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(t.as_ptr())) };
        if !j.is_null() && unsafe { IsWindowVisible(j) } != 0 {
            let mut r = Ret::default();
            let dpi = unsafe { GetDpiForWindow(j) }.max(96);
            let alto = (26 * dpi / 96) as i32;
            if unsafe { GetWindowRect(j, &mut r) } != 0 && m.x >= r.l && m.x < r.r && m.y >= r.t && m.y < r.t + alto
                && unsafe { GetAncestor(WindowFromPoint(Ponto { x: m.x, y: m.y }), 2) } == j {
                let (cx, cy) = ((m.x - r.l) as u32 & 0xFFFF, (m.y - r.t) as u32 & 0xFFFF);
                unsafe { PostMessageW(j, WM_TOPO, 3, (cx | (cy << 16)) as isize); }
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), codigo, w, l) }
}

fn iniciar_gancho() {
    std::thread::spawn(|| unsafe {
        SetProcessDpiAwarenessContext(-4); // coordenadas reais de tela (mesmas do gancho de mouse)
        let h = SetWindowsHookExW(13, gancho_teclado, GetModuleHandleW(PCWSTR::null()), 0); // WH_KEYBOARD_LL
        if h.is_null() { return; }
        SetWindowsHookExW(14, gancho_mouse, GetModuleHandleW(PCWSTR::null()), 0); // WH_MOUSE_LL
        let mut m: Msg = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {}
    });
}

fn ler_menu_ligado(raiz: &Path) {
    let ligado = std::fs::read_to_string(raiz.join("config").join("barra.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v.get("menu_iniciar").and_then(|b| b.as_bool()))
        .unwrap_or(true);
    MENU_LIGADO.store(ligado, Ordering::Release);
}

fn ler_central_ligada(raiz: &Path) {
    let ligada = std::fs::read_to_string(raiz.join("config").join("barra.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v.get("central").and_then(|b| b.as_bool()))
        .unwrap_or(true);
    CENTRAL_LIGADA.store(ligada, Ordering::Release);
}

fn vigiar() {    // uma cópia só
    let nome = HSTRING::from("Local\\EnhancerWinOS-Vigia");
    unsafe { CreateMutexW(std::ptr::null(), 1, PCWSTR(nome.as_ptr())); if GetLastError() == 183 { return; } }
    let exe = std::env::current_exe().unwrap_or_default();
    let pasta = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let raiz = pasta.parent().map(Path::to_path_buf).unwrap_or_default();
    let trava = raiz.join("config").join("desligado-por-seguranca.txt");
    let mut injetado: Option<(u32, Instant, usize)> = None;
    let mut quedas: Vec<Instant> = vec![];
    let mut sem_pecas = 0u32;
    registrar(&raiz, "vigia iniciado");
    ler_menu_ligado(&raiz);
    ler_central_ligada(&raiz);
    iniciar_gancho();
    loop {
        std::thread::sleep(Duration::from_secs(2));
        ler_menu_ligado(&raiz);
        ler_central_ligada(&raiz);
        if trava.exists() { registrar(&raiz, "desligado por seguranca; saindo"); return; }
        let Some(pid) = pid_barra() else { continue };
        if injetado.map(|(p, _, _)| p) == Some(pid) { continue; }
        // a barra reiniciou: só conta como queda se o Explorer CAIU (erro) logo depois de carregarmos
        if let Some((antigo, quando, h)) = injetado.take() {
            let caiu = foi_queda(h);
            if caiu && quando.elapsed() < Duration::from_secs(90) { quedas.push(Instant::now()); }
            registrar(&raiz, &format!("barra {antigo} reiniciou ({})", if caiu { "queda" } else { "reinicio normal" }));
        }
        quedas.retain(|t| t.elapsed() < Duration::from_secs(600));
        if quedas.len() >= 2 {
            let _ = std::fs::write(&trava, "A barra de tarefas do Windows deu erro 2 vezes logo depois de receber o visual do Enhancer, então ele pausou o efeito da barra (o resto continua funcionando).\r\nUse \"Ligar de novo\" no painel para tentar outra vez.");
            registrar(&raiz, "2 quedas seguidas: pausando o efeito da barra");
            return;
        }
        std::thread::sleep(Duration::from_millis(2500)); // dá tempo da barra montar a interface
        let Some(dll) = dll_mais_nova(&pasta) else { registrar(&raiz, "modulo nao encontrado"); return };
        let _ = std::fs::remove_file(std::env::temp_dir().join("enhancer-barra.estado"));
        let r = injetar(pid, &dll);
        registrar(&raiz, &format!("carregado no explorer {pid}: 0x{:08X}", r.0));
        injetado = Some((pid, Instant::now(), abrir_processo(pid)));
        if r.is_err() { continue; }
        // confere se o módulo achou as peças da barra (se o Windows mudou a barra, não acha)
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(20) && !estado_ok(pid) { std::thread::sleep(Duration::from_millis(500)); }
        if estado_ok(pid) { sem_pecas = 0; } else {
            sem_pecas += 1;
            registrar(&raiz, "pecas da barra nao encontradas");
            if sem_pecas >= 2 {
                let _ = std::fs::write(&trava, "Esta versão do Windows mudou a barra de tarefas e o Enhancer não reconheceu as peças. Ele foi desligado para não causar problemas.\r\nAtualize o Enhancer WinOS ou apague este arquivo para tentar de novo.");
                registrar(&raiz, "barra diferente: desligando");
                return;
            }
        }
    }
}

fn main() {
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--vigiar") { vigiar(); return; }
    // A DLL pode vir como argumento (cada versão com um nome, porque a antiga fica presa no explorer)
    let dll = arg.map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().and_then(dll_mais_nova)))
        .unwrap_or_default();
    let Some(pid) = esperar_barra(Duration::from_secs(60)) else { std::process::exit(2) };
    std::thread::sleep(Duration::from_millis(1500));
    std::process::exit(injetar(pid, &dll).0);
}
