//! Un autre programme, pour les tests : ce même binaire relancé, qui obéit à nos ordres. Ses fenêtres sont hors de tout
//! écran et ne prennent jamais le clavier.

use std::io::{BufRead, BufReader, Lines, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassExW, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos,
    WINDOW_EX_STYLE, WNDCLASSEXW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

const CHILD: &str = "AZURIA_TEST_OTHER_PROGRAM";

/// Où sont ses fenêtres : gauche, haut, droite, bas.
pub const PLACE: (i32, i32, i32, i32) = (20_000, 20_000, 20_300, 20_200);

/// Arrêté quand la valeur disparaît.
pub struct Other {
    child: Child,
    answers: Lines<BufReader<ChildStdout>>,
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
        let answers = BufReader::new(child.stdout.take().unwrap()).lines();
        Other { child, answers }
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Donne un ordre et attend sa réponse.
    pub fn ask(&mut self, order: &str) -> String {
        writeln!(self.child.stdin.as_mut().unwrap(), "{order}").unwrap();
        let answer =
            self.answers.by_ref().map(Result::unwrap).find_map(|line| Some(line.strip_prefix('=')?.to_owned()));
        answer.expect("l'autre programme s'est arrêté")
    }
}

impl Drop for Other {
    fn drop(&mut self) {
        drop(self.child.stdin.take()); // fin des ordres : il s'arrête de lui-même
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
        let answer = match order.as_str() {
            "twin" => crate::process::twin_lead().unwrap().is_some(),
            "window" => {
                last = window(w!("STATIC"));
                true
            }
            "shell window" => {
                window(shell_class());
                true
            }
            "move" => {
                let (left, top, ..) = PLACE;
                // SAFETY: fenêtre de ce fil.
                unsafe { SetWindowPos(last, None, left + 10, top, 300, 200, SWP_NOACTIVATE | SWP_NOZORDER) }.unwrap();
                true
            }
            other => panic!("ordre inconnu : {other}"),
        };
        println!("\n={answer}");
    }
}

fn window(class: PCWSTR) -> HWND {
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

/// Une classe du même nom que celle du bureau de l'Explorateur, propre à ce programme.
fn shell_class() -> PCWSTR {
    unsafe extern "system" fn plain(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: traitement par défaut des arguments reçus de Windows.
        unsafe { DefWindowProcW(window, message, w, l) }
    }
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(plain),
        lpszClassName: w!("WorkerW"),
        ..Default::default()
    };
    // SAFETY: structure complète, nom statique.
    assert_ne!(unsafe { RegisterClassExW(&class) }, 0);
    class.lpszClassName
}
