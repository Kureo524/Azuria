//! Un autre programme, pour les tests : ce même binaire relancé, qui obéit à nos ordres. Ses fenêtres sont hors de tout
//! écran et ne prennent jamais le clavier.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, HWND_TOPMOST, RegisterClassExW,
    SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOW_LONG_PTR_INDEX, WNDCLASSEXW, WS_EX_TRANSPARENT, WS_MAXIMIZE,
    WS_MINIMIZE, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, w};

const CHILD: &str = "AZURIA_TEST_OTHER_PROGRAM";

/// Où sont ses fenêtres : gauche, haut, droite, bas.
pub const PLACE: (i32, i32, i32, i32) = (20_000, 20_000, 20_300, 20_200);

/// Arrêté quand la valeur disparaît.
pub struct Other {
    child: Child,
    answers: Receiver<String>,
}

impl Other {
    pub fn launch(program: &Path) -> Other {
        let mut child = Command::new(program)
            .args(["--exact", "testing::other_program", "--nocapture"])
            .env(CHILD, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let (send, answers) = channel();
        std::thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                if let Some(answer) = line.strip_prefix('=') {
                    let _ = send.send(answer.to_owned());
                }
            }
        });
        Other { child, answers }
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Est-il fini ?
    pub fn ended(&mut self) -> bool {
        self.child.try_wait().unwrap().is_some()
    }

    /// Donne un ordre et attend sa réponse.
    pub fn ask(&mut self, order: &str) -> String {
        writeln!(self.child.stdin.as_mut().unwrap(), "{order}").unwrap();
        self.answers.recv_timeout(Duration::from_secs(60)).expect("l'autre programme ne répond pas")
    }
}

impl Drop for Other {
    fn drop(&mut self) {
        // Il n'a rien à finir : bloqué ou non, il ne reste pas derrière le test.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Le programme lui-même. Lancé comme un test ordinaire, il ne fait rien.
#[test]
fn other_program() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let mut last = HWND::default();
    for order in std::io::stdin().lines().map(Result::unwrap) {
        let mut answer = true;
        if order == "identity" {
            println!("\n={}", crate::process::identity().unwrap());
            continue;
        }
        match order.as_str() {
            "twin" => answer = crate::process::twin_lead().unwrap().is_some(),
            "window" => last = window(w!("STATIC")),
            "frozen bar" => _ = window(shell_class(w!("Azuria.Test.Frozen"))),
            // Une barre qu'on montre ensuite, comme l'Explorateur.
            "bar" => {
                last = window(shell_class(w!("Azuria.Test.Shown")));
                // SAFETY: fenêtre de ce fil.
                let _ = unsafe { ShowWindow(last, SW_HIDE) };
            }
            "show" => {
                // SAFETY: fenêtre de ce fil.
                let _ = unsafe { ShowWindow(last, SW_SHOWNA) };
            }
            "shell window" => _ = window(shell_class(w!("WorkerW"))),
            // Seulement l'état lu par Windows : une vraie fenêtre maximisée irait sur un écran.
            "maximized" => toggle(last, GWL_STYLE, WS_MAXIMIZE.0),
            "minimized" => toggle(last, GWL_STYLE, WS_MINIMIZE.0),
            "mouse through" => toggle(last, GWL_EXSTYLE, WS_EX_TRANSPARENT.0),
            // Comme une fenêtre d'un autre bureau virtuel : visible pour Windows, montrée nulle part.
            "cloak" => cloak(last, true),
            "uncloak" => cloak(last, false),
            "move" => {
                let (left, top, ..) = PLACE;
                // SAFETY: fenêtre de ce fil.
                unsafe { SetWindowPos(last, None, left + 10, top, 300, 200, SWP_NOACTIVATE | SWP_NOZORDER) }.unwrap();
            }
            other => panic!("ordre inconnu : {other}"),
        }
        println!("\n={answer}");
    }
}

/// Pose ou retire un style.
fn toggle(window: HWND, which: WINDOW_LONG_PTR_INDEX, style: u32) {
    // SAFETY: fenêtre de ce fil ; un style, pas un pointeur.
    unsafe { SetWindowLongPtrW(window, which, GetWindowLongPtrW(window, which) ^ style as isize) };
}

fn cloak(window: HWND, hidden: bool) {
    let hidden = BOOL::from(hidden);
    // SAFETY: fenêtre de ce fil, valeur à nous de la taille annoncée.
    unsafe { DwmSetWindowAttribute(window, DWMWA_CLOAK, (&raw const hidden).cast(), size_of::<BOOL>() as u32) }
        .unwrap();
}

/// Une fenêtre d'application visible, hors de tout écran.
pub fn window(class: PCWSTR) -> HWND {
    let (left, top, right, bottom) = PLACE;
    let (width, height) = (right - left, bottom - top);
    // SAFETY: classe connue de Windows ou enregistrée ci-dessous, aucune donnée passée à la fenêtre.
    unsafe {
        let style = WINDOW_EX_STYLE(0);
        let window =
            CreateWindowExW(style, class, w!("essai"), WS_POPUP, left, top, width, height, None, None, None, None)
                .unwrap();
        SetWindowPos(window, None, left, top, width, height, SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW).unwrap();
        window
    }
}

/// Devant toutes les autres, sans prendre le clavier.
pub fn to_the_top(window: HWND) {
    // SAFETY: fenêtre de ce fil.
    unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) }.unwrap();
}

/// Une classe du même nom que l'une de celles de l'Explorateur, propre à ce programme.
pub fn shell_class(name: PCWSTR) -> PCWSTR {
    unsafe extern "system" fn plain(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: traitement par défaut des arguments reçus de Windows.
        unsafe { DefWindowProcW(window, message, w, l) }
    }
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(plain),
        lpszClassName: name,
        ..Default::default()
    };
    // SAFETY: structure complète, nom statique.
    assert_ne!(unsafe { RegisterClassExW(&class) }, 0);
    class.lpszClassName
}
