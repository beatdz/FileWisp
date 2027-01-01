//! Settings: a plain `key=value` text file.
use crate::search::Sort;
use crate::theme::Mode;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Window x, y, width, height in real pixels.
    pub rect: Option<[i32; 4]>,
    pub maximized: bool,
    /// Widths of Name, Size and Modified at 96 dpi; Path takes the rest.
    pub cols: [i32; 3],
    pub sort: Sort,
    pub desc: bool,
    pub case: bool,
    pub marks: bool,
    pub tray: bool,
    pub hotkey: bool,
    /// The user has been told once that closing the window keeps the program running.
    pub told: bool,
    pub theme: Mode,
    /// Language tag, empty to follow Windows, None until the user has been asked.
    pub lang: Option<String>,
    /// Folders kept out of the results.
    pub exclude: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { rect: None, maximized: false, cols: [320, 88, 140], sort: Sort::Name, desc: false, case: false, marks: false, tray: true, hotkey: false, told: false, theme: Mode::Auto, lang: None, exclude: vec![] }
    }
}

impl Config {
    pub fn load(p: &Path) -> Config {
        let mut c = Config::default();
        let nums = |v: &str| -> Vec<i32> { v.split(',').filter_map(|x| x.trim().parse().ok()).collect() };
        for (k, v) in std::fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            let on = v == "1";
            match k {
                "rect" => c.rect = nums(v).try_into().ok().filter(|r: &[i32; 4]| r[2] > 100 && r[3] > 100),
                "cols" => {
                    if let Ok(x) = <[i32; 3]>::try_from(nums(v)) {
                        c.cols = x.map(|w| w.clamp(30, 3000));
                    }
                }
                "maximized" => c.maximized = on,
                "sort" => {
                    c.sort = match v {
                        "path" => Sort::Path,
                        "size" => Sort::Size,
                        "date" => Sort::Date,
                        _ => Sort::Name,
                    }
                }
                "desc" => c.desc = on,
                "case" => c.case = on,
                "marks" => c.marks = on,
                "tray" => c.tray = on,
                "hotkey" => c.hotkey = on,
                "told" => c.told = on,
                "theme" => {
                    c.theme = match v {
                        "light" => Mode::Light,
                        "dark" => Mode::Dark,
                        _ => Mode::Auto,
                    }
                }
                "lang" => c.lang = Some(v.into()),
                "exclude" if !v.is_empty() => c.exclude.push(v.into()),
                _ => {}
            }
        }
        c
    }
    pub fn save(&self, p: &Path) {
        let sort = match self.sort {
            Sort::Name => "name",
            Sort::Path => "path",
            Sort::Size => "size",
            Sort::Date => "date",
        };
        let theme = match self.theme {
            Mode::Auto => "auto",
            Mode::Light => "light",
            Mode::Dark => "dark",
        };
        let mut s = String::new();
        if let Some([x, y, w, h]) = self.rect {
            s += &format!("rect={x},{y},{w},{h}\n");
        }
        let [a, b, c] = self.cols;
        s += &format!("cols={a},{b},{c}\nsort={sort}\ntheme={theme}\n");
        for (k, v) in [
            ("maximized", self.maximized),
            ("desc", self.desc),
            ("case", self.case),
            ("marks", self.marks),
            ("tray", self.tray),
            ("hotkey", self.hotkey),
            ("told", self.told),
        ] {
            s += &format!("{k}={}\n", v as u8);
        }
        if let Some(l) = &self.lang {
            s += &format!("lang={l}\n");
        }
        self.exclude.iter().for_each(|e| s += &format!("exclude={e}\n"));
        // Write aside, then rename: losing power halfway never loses the old settings.
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let p = std::env::temp_dir().join(format!("filewisp-test-cfg-{}.ini", std::process::id()));
        let c = Config { rect: Some([-8, 5, 900, 600]), sort: Sort::Date, desc: true, theme: Mode::Dark, lang: Some("pt-BR".into()), exclude: vec!["C:\\Tài liệu=cũ".into(), "D:\\x".into()], ..Default::default() };
        c.save(&p);
        assert_eq!(Config::load(&p), c);
        std::fs::write(&p, "rect=1,2\ncols=a\nsort=??\njunk\n=\nexclude=\n").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        std::fs::remove_file(&p).unwrap();
    }
}
