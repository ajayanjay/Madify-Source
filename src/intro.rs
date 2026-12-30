//! The first-run welcome (animation, appearance, preferences, account) and the Google account card.
use super::ui::*;
use super::*;
use crate::google::{self, Account};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub struct Intro {}

type LoginResult = Result<(Account, Vec<u8>, String), String>;
pub struct Login {
    rx: Receiver<LoginResult>,
    stop: Arc<AtomicBool>,
}

impl Drop for Login {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl App {
    // ---- account ----

    pub(super) fn load_account(&mut self) {
        if !self.private {
            self.account = load(&self.dir, "akun.json");
            self.load_photo();
        }
    }

    fn load_photo(&mut self) {
        self.photo = self.account.as_ref().and_then(|_| Image::from_file(&self.dir.join("akun-foto"))).map(Rc::new);
    }

    pub(super) fn first_name(&self) -> Option<&str> {
        self.account.as_ref().and_then(|a| a.name.split_whitespace().next())
    }

    pub(super) fn login(&mut self) {
        let Some(cfg) = google::config(&self.dir) else {
            self.modals.push(Modal::Msg(
                tr("Versi ini belum mendukung login Google. Semua fitur lain tetap jalan tanpa akun.").into(),
            ));
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.login = Some(Login { rx, stop: stop.clone() });
        let (hwnd, drive) = (self.hwnd.0 as isize, self.set.drive_sync);
        std::thread::spawn(move || {
            let r = google::login(&cfg, &stop, drive, |url| unsafe {
                windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
            });
            let _ = tx.send(r);
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_LOGIN, WPARAM(0), LPARAM(0)) };
        });
    }

    pub(super) fn login_done(&mut self) {
        let Some(r) = self.login.as_ref().and_then(|l| l.rx.try_recv().ok()) else { return };
        self.login = None;
        match r {
            Ok((a, photo, refresh)) => {
                self.photo = None; // GDI+ locks the old file while its image is in use
                let file = self.dir.join("akun-foto");
                let _ = if photo.is_empty() { std::fs::remove_file(&file) } else { std::fs::write(&file, photo) };
                Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "akun.json", &a);
                self.account = Some(a);
                self.load_photo();
                if self.set.drive_sync {
                    self.save_refresh(&refresh);
                    self.start_sync();
                }
            }
            Err(e) => self.modals.push(Modal::Msg(format!("{}\n\n{e}", tr("Login gagal. Coba lagi.")))),
        }
    }

    pub(super) fn logout(&mut self) {
        self.account = None;
        self.photo = None;
        for f in ["akun.json", "akun-foto"] {
            let _ = std::fs::remove_file(self.dir.join(f));
        }
        self.forget_sync();
    }

    pub(super) fn avatar(&self, c: &Canvas, r: &RECT) {
        let (ga, gb) = self.grad();
        let half = (r.right - r.left) / 2;
        c.round2(r, half, ga, gb);
        match (&self.photo, self.first_name().and_then(|n| n.chars().next())) {
            (Some(p), _) => c.image_round(p, &inset(r, self.s(2)), half - self.s(2)),
            (None, Some(ch)) => c.text(&ch.to_uppercase().collect::<String>(), r, &self.fonts.title, 0xffffff, CENTER),
            _ => c.text("\u{E77B}", r, &self.fonts.icon, 0xffffff, CENTER),
        }
    }

    /// The account card, used in settings and in the welcome. 104 high.
    pub(super) fn account_card(&mut self, c: &Canvas, r: RECT) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        self.card(c, &r, 0.0);
        self.avatar(c, &rect(r.left + s(20), r.top + s(20), s(64), s(64)));
        let (title, sub, label, hit, main) = match (&self.account, &self.login) {
            (Some(a), _) => {
                let status = match self.sync_state {
                    1 => tr("menyinkronkan…"),
                    3 => tr("sinkron tertunda"),
                    _ if self.refresh.is_some() => tr("tersinkron lewat Drive"),
                    _ => "",
                };
                let sub = if status.is_empty() { a.email.clone() } else { format!("{} · {}", a.email, status) };
                (a.name.clone(), sub, "Keluar dari akun", Hit::Logout, false)
            }
            (None, Some(_)) => (
                tr("Menunggu di browser…").to_string(), tr("Selesaikan login di browser yang baru terbuka").to_string(), "Batal", Hit::Logout, false,
            ),
            _ => {
                let ready = google::config(&self.dir).is_some();
                let sub = if ready { tr("Nama dan foto profilmu tampil di Madify") } else { tr("Versi ini belum mendukung login Google. Semua fitur lain tetap jalan tanpa akun.") };
                (tr("Belum masuk").to_string(), sub.to_string(), if ready { "Masuk dengan Google" } else { "" }, Hit::Login, ready)
            }
        };
        let bw = if label.is_empty() { 0 } else { c.text_width(tr(label), &self.fonts.semi) + s(40) };
        let b = rect(r.right - s(20) - bw, r.top + s(33), bw, s(38));
        let l = r.left + s(102);
        c.text(&title, &RECT { left: l, top: r.top + s(28), right: b.left - s(12), bottom: r.top + s(54) }, &self.fonts.title, k.text, LEFT);
        c.text(&sub, &RECT { left: l, top: r.top + s(54), right: b.left - s(12), bottom: r.top + s(76) }, &self.fonts.small, k.dim, LEFT);
        if !label.is_empty() {
            self.pill(c, b, "", label, hit, main);
        }
    }

    // ---- welcome ----

}
