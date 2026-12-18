//! Remote machine and storage integration.

use crate::{
    deck::{blank, tile, Tiles, BG, DIM, GREEN, RED, YELLOW},
    util::*,
};
use regex::Regex;
use serde_json::{json as val, Value};
use std::{
    path::Path,
    sync::{LazyLock, Mutex},
};

/// Exit status of the probe on a host that is not macOS.
const NOT_MAC: i32 = 65;
const PROBE: &str = r#"
[ "$(uname -s)" = Darwin ] || exit 65
mem=$(sysctl -n hw.memsize) || exit 1
# Delta mode reports traffic over the one-second interval in the second sample.
sample=$(LC_ALL=C top -l 2 -n 0 -s 1 -c d)
network=$(printf '%s\n' "$sample" | awk '/^Networks:/{if (++n == 2) print $3, $5}')
cpu=$(printf '%s\n' "$sample" | awk '/CPU usage/{u=$3; s=$5} END{gsub("%","",u); gsub("%","",s); print u+s}')
free=$(memory_pressure 2>/dev/null | awk -F': ' '/free percentage/{gsub("%","",$2); print $2}')
read dtot davail <<< "$(df -k /System/Volumes/Data | awk 'NR==2{print $2, $4}')"
boot=$(sysctl -n kern.boottime | awk -F'[ ,]' '{print $4}')
printf '%s\n' "$mem" "$cpu" "$free" "$dtot" "$davail" "$boot"
printf 'network\t%s\n' "$network"
df -kP | awk '{i=index($0," /Volumes/"); if (i>0 && $2+0 >= 104857600) printf "%s\t%s\t%s\n", $2,$4,substr($0,i+10)}'
"#;
const GIB: f64 = 1073741824.;
const KIB_GIB: f64 = 1048576.;
const CLEAN_COLOR: &str = "#ff9e64";
#[derive(Clone, Debug)]
struct Volume {
    name: String,
    total: f64,
    free: f64,
}
#[derive(Clone, Debug)]
struct Network {
    down: String,
    up: String,
}

impl Network {
    // top prints packet counts followed by scaled byte counts, e.g. 12/345K.
    fn parse(sample: &str) -> Option<Self> {
        fn bytes(field: &str) -> Option<String> {
            let (_, value) = field.split_once('/')?;
            let unit = value.chars().last()?;
            if !matches!(unit, 'B' | 'K' | 'M' | 'G' | 'T') {
                return None;
            }
            let amount = value.strip_suffix(unit)?.parse::<f64>().ok()?;
            (amount.is_finite() && amount >= 0.).then(|| value.to_owned())
        }
        let mut fields = sample.split_whitespace();
        Some(Self {
            down: bytes(fields.next()?)?,
            up: bytes(fields.next()?)?,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub name: String,
    pub ssh: Option<String>,
    pub mole: bool,
    online: bool,
    /// Whether a probe has finished since the machine was configured.
    checked: bool,
    /// Why the last probe failed, for the deck's `OFF` tile and the dashboard.
    reason: Option<super::ssh::Reason>,
    cpu: f64,
    network: Option<Network>,
    mem_used: f64,
    mem_gb: f64,
    disk_used: f64,
    disk_free: f64,
    uptime: f64,
    volumes: Vec<Volume>,
    health: Value,
    pub dry: Value,
    trash: Option<(i64, f64)>,
}
pub fn configured(cfg: &Value) -> Vec<Machine> {
    cfg.get("machines")
        .map(|v| {
            list(v)
                .iter()
                .map(|v| Machine {
                    name: text(&v["name"]).into(),
                    ssh: v["ssh"]
                        .as_str()
                        .filter(|s| !s.is_empty() && *s != "local")
                        .map(str::to_owned),
                    mole: v["mole"] == true,
                    ..Machine::default()
                })
                .collect()
        })
        .unwrap_or_else(|| {
            vec![Machine {
                name: "This Mac".into(),
                ..Machine::default()
            }]
        })
}
impl Machine {
    /// 다른 모듈의 테스트가 휴지통 상세를 가진 기기를 만든다.
    #[cfg(test)]
    pub(crate) fn sample(name: &str, online: bool, trash: Option<(i64, f64)>) -> Self {
        Self {
            name: name.into(),
            online,
            trash,
            ..Self::default()
        }
    }
    #[cfg(test)]
    pub(crate) fn trash(&self) -> Option<(i64, f64)> {
        self.trash
    }
    pub fn keep_detail(&mut self, old: &Self) {
        if self.name == old.name && self.host() == old.host() && self.online {
            self.trash = old.trash;
        }
    }
    pub fn reload_dry(&mut self, home: &Path) {
        self.dry = dry_info(home, self.key());
    }
    pub fn dry_due(&self) -> bool {
        self.health_score().is_some()
            && !number(&self.dry["at"]).is_some_and(|t| (now() as f64 - t) < 21600.)
    }
    fn host(&self) -> Option<&str> {
        self.ssh.as_deref()
    }
    fn key(&self) -> &str {
        self.host().unwrap_or("local")
    }
    fn health_score(&self) -> Option<f64> {
        self.health
            .is_object()
            .then(|| number(&self.health["health_score"]).unwrap_or_default())
    }
    fn network_status(&self) -> String {
        self.network.as_ref().map_or_else(
            || "NET N/A".into(),
            |n| format!("NET ↓{}/s ↑{}/s", n.down, n.up),
        )
    }
    fn parse(&mut self, out: &str) -> Option<()> {
        let mut lines = out.lines();
        let mem = lines.next()?.trim().parse::<f64>().ok()?;
        let cpu = lines.next()?.trim().parse::<f64>().ok()?;
        let free = lines.next()?.trim().parse::<f64>().ok();
        let total = lines.next()?.trim().parse::<f64>().ok()?;
        let avail = lines.next()?.trim().parse::<f64>().ok()?;
        let boot = lines.next()?.trim().parse::<f64>().ok()?;
        self.cpu = cpu;
        self.mem_used = free.map_or(0., |x| 100. - x);
        self.mem_gb = mem / GIB;
        self.disk_used = if total > 0. {
            (1. - avail / total) * 100.
        } else {
            0.
        };
        self.disk_free = avail / KIB_GIB;
        self.uptime = (now() as f64 - boot) / 86400.;
        self.network = None;
        self.volumes = lines
            .filter_map(|s| {
                if let Some(sample) = s.strip_prefix("network\t") {
                    self.network = Network::parse(sample);
                    return None;
                }
                let mut col = s.splitn(3, '\t');
                Some(Volume {
                    total: col.next()?.parse::<f64>().ok()? / KIB_GIB,
                    free: col.next()?.parse::<f64>().ok()? / KIB_GIB,
                    name: col.next()?.into(),
                })
            })
            .collect();
        self.online = true;
        Some(())
    }
    /// `unknown` before the first probe, then `online` or `offline`.
    pub fn state(&self) -> &'static str {
        match (self.checked, self.online) {
            (false, _) => "unknown",
            (true, true) => "online",
            (true, false) => "offline",
        }
    }
    pub fn reason(&self) -> Option<super::ssh::Reason> {
        self.reason
    }
    fn refresh(mut self, home: &Path, detail: bool) -> Self {
        use super::ssh::{classify, Reason};
        self.reason = match host(self.host(), PROBE, 25) {
            Ok(out) if out.status.success() => self
                .parse(String::from_utf8_lossy(&out.stdout).trim())
                .map_or(Some(Reason::Unreadable), |()| None),
            Ok(out) if out.status.code() == Some(NOT_MAC) => Some(Reason::NotMac),
            Ok(out) if out.status.code() == Some(255) && self.host().is_some() => {
                Some(classify(&String::from_utf8_lossy(&out.stderr)))
            }
            Ok(_) => Some(Reason::Unreadable),
            Err(_) => Some(Reason::Timeout),
        };
        self.checked = true;
        if self.mole {
            self.health = json(host(self.host(), "mo status --json 2>/dev/null", 30));
            self.dry = dry_info(home, self.key());
            if detail {
                self.trash = trash_info(&self);
            }
        }
        self
    }
}
pub fn collect(cfg: &Value, home: &Path, device: Option<usize>) -> Vec<Machine> {
    std::thread::scope(|s| {
        let tasks: Vec<_> = configured(cfg)
            .into_iter()
            .enumerate()
            .map(|(i, m)| s.spawn(move || m.refresh(home, device == Some(i))))
            .collect();
        tasks.into_iter().map(|t| t.join().unwrap()).collect()
    })
}
fn trash_info(m: &Machine) -> Option<(i64, f64)> {
    let r = host(
        m.host(),
        "ls -A ~/.Trash | grep -v '^.DS_Store$' | wc -l; du -sk ~/.Trash | cut -f1",
        60,
    )
    .ok();
    if let Some(r) = r.filter(|r| {
        !String::from_utf8_lossy(&r.stderr)
            .to_lowercase()
            .contains("not permitted")
    }) {
        let s = String::from_utf8_lossy(&r.stdout);
        let mut parts = s.split_whitespace();
        if let (Some(n), Some(kb)) = (
            parts.next().and_then(|n| n.parse().ok()),
            parts.next().and_then(|n| n.parse::<f64>().ok()),
        ) {
            return Some((n, kb / KIB_GIB));
        }
    }
    m.health_score().map(|_| {
        (
            -1,
            number(&m.health["trash_size"]).unwrap_or_default() / GIB,
        )
    })
}

static ANSI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").unwrap());
static CLEAN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Potential space:\s*([\d.]+)\s*([KMGT]?B)").unwrap());
static PURGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Would free(?: approximately)?:\s*([\d.]+)\s*([KMGT]?B)[^|\n]*\|\s*Items:\s*(\d+)")
        .unwrap()
});
static FREED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:Removed|space freed):\s*([\d.]+\s*[KMGT]?B)").unwrap());
static CACHE: Mutex<()> = Mutex::new(());
fn size(v: &regex::Captures<'_>) -> Option<f64> {
    let n = v[1].parse::<f64>().ok()?;
    Some(
        n * match &v[2] {
            "TB" => 1024.,
            "GB" => 1.,
            "MB" => 1. / 1024.,
            "KB" => 1. / KIB_GIB,
            _ => 1. / GIB,
        },
    )
}
fn dry_info(home: &Path, key: &str) -> Value {
    read(home.join(".cache/d200/mole_dryrun.json"))[key].clone()
}
pub fn dry_run(m: &Machine, home: &Path, force: bool) {
    if !m.mole
        || (!force
            && number(&dry_info(home, m.key())["at"]).is_some_and(|t| (now() as f64 - t) < 21600.))
    {
        return;
    }
    let purge =
        output(host(m.host(), "mo purge --dry-run 2>&1 | tail -5", 300)).unwrap_or_default();
    let clean =
        output(host(m.host(), "mo clean --dry-run 2>&1 | tail -8", 400)).unwrap_or_default();
    let purge = ANSI.replace_all(&purge, "");
    let clean = ANSI.replace_all(&clean, "");
    let _guard = CACHE.lock().unwrap();
    let path = home.join(".cache/d200/mole_dryrun.json");
    let mut data = read(&path);
    let mut row = data[m.key()].as_object().cloned().unwrap_or_default();
    if let Some(c) = PURGE.captures(&purge) {
        row.insert("purge_gb".into(), val!(size(&c)));
        row.insert("purge_items".into(), val!(c[3].parse::<u64>().ok()));
    } else if [
        "no artifacts were removed",
        "nothing to clean",
        "nothing to purge",
    ]
    .iter()
    .any(|s| purge.to_lowercase().contains(s))
    {
        row.insert("purge_gb".into(), val!(0.));
        row.insert("purge_items".into(), val!(0));
    }
    if let Some(c) = CLEAN.captures(&clean) {
        row.insert("clean_gb".into(), val!(size(&c)));
    }
    row.insert("at".into(), val!(now()));
    if !data.is_object() {
        data = val!({});
    }
    data[m.key()] = Value::Object(row);
    if std::fs::create_dir_all(path.parent().unwrap()).is_ok() {
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        if std::fs::write(&tmp, data.to_string()).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Clean,
    Purge,
    Trash,
}
impl Action {
    pub const ALL: [Self; 3] = [Self::Clean, Self::Purge, Self::Trash];
    pub fn title(self) -> &'static str {
        match self {
            Self::Clean => "캐시·로그 정리",
            Self::Purge => "빌드 산출물 정리",
            Self::Trash => "휴지통 영구 비우기",
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Self::Clean => "앱 캐시·로그·임시 파일 (mo clean)",
            Self::Purge => "node_modules·.venv·dist 등",
            Self::Trash => "휴지통의 항목을 영구 삭제",
        }
    }
}
pub fn cleanup(m: &Machine, action: Action) -> (bool, String) {
    if !m.mole {
        return (false, "Mole 없음".into());
    }
    let before = (action == Action::Trash).then(|| trash_info(m)).flatten();
    let result = match action {
        Action::Clean => host(
            m.host(),
            "set -o pipefail; mo clean < /dev/null 2>&1 | tail -12",
            900,
        ),
        Action::Purge => host(
            m.host(),
            "set -o pipefail; mo purge --yes 2>&1 | tail -6",
            900,
        ),
        Action::Trash if m.host().is_none() => run(
            std::process::Command::new("osascript")
                .args(["-e", "tell application \"Finder\" to empty trash"]),
            "",
            600,
        ),
        Action::Trash => host(
            m.host(),
            "find ~/.Trash -mindepth 1 -maxdepth 1 ! -name .DS_Store -exec rm -rf {} +",
            600,
        ),
    };
    let Ok(r) = result else {
        return (false, result.unwrap_err().to_string());
    };
    let ok = r.status.success();
    let text = String::from_utf8_lossy(if r.stdout.is_empty() {
        &r.stderr
    } else {
        &r.stdout
    });
    let out = ANSI.replace_all(&text, "");
    if action == Action::Trash && ok {
        let freed = before.zip(trash_info(m)).map_or(0., |(a, b)| a.1 - b.1);
        return (
            true,
            if freed >= 0.1 {
                format!("{freed:.1}GB 비움")
            } else {
                "비움 완료".into()
            },
        );
    }
    if let Some(c) = FREED.captures(&out) {
        return (ok || action == Action::Purge, format!("{} 확보", &c[1]));
    }
    let message = if out.to_lowercase().contains("no artifacts were removed") {
        "지울 산출물이 없어요"
    } else if out.to_lowercase().contains("no additional space") {
        "이미 깨끗해요"
    } else {
        out.trim()
            .lines()
            .last()
            .unwrap_or(if ok { "완료" } else { "실패" })
    };
    (ok, message.chars().take(60).collect())
}

fn used(v: f64, warning: f64) -> &'static str {
    if v >= 90. {
        RED
    } else if v >= warning {
        YELLOW
    } else {
        GREEN
    }
}
fn gb(v: f64) -> String {
    if v >= 1024. {
        format!("{:.1}TB", v / 1024.)
    } else if v >= 10. {
        format!("{v:.0}GB")
    } else {
        format!("{v:.1}GB")
    }
}
fn meter(h: &str, title: String, sub: String, v: f64, c: &'static str) -> crate::deck::Tile {
    let mut t = tile(h, title, sub, c);
    t.ratio = Some(v);
    t
}
fn offline(m: &Machine) -> crate::deck::Tile {
    let sub = m.reason.map_or("연결 안 됨", super::ssh::Reason::short);
    let mut t = tile(&m.name, "OFF", sub, RED);
    t.border = Some(RED);
    t
}
pub fn render(ms: &[Machine], cfg: &Value) -> Tiles {
    let mut p = blank();
    for (i, m) in ms.iter().take(4).enumerate() {
        let i = i as u8;
        if !m.online {
            p.insert(i, offline(m));
            p.insert(i + 5, tile(&m.name, "-", "", DIM));
            continue;
        }
        let health = m.health_score();
        let head = health.map_or_else(|| format!("{:.0}GB", m.mem_gb), |h| format!("건강 {h}"));
        let mut t = tile(
            &m.name,
            "",
            format!("{head} · 가동 {:.0}일", m.uptime),
            "#c0caf5",
        );
        t.bars = [
            ("CPU", m.cpu, 70.),
            ("메모리", m.mem_used, 75.),
            ("디스크", m.disk_used, 80.),
        ]
        .into_iter()
        .map(|(n, v, w)| (n.into(), Some(v / 100.), used(v, w), format!("{v:.0}%")))
        .collect();
        t.bars
            .push((String::new(), None, "#c0caf5", m.network_status()));
        t.border = if (m.cpu / 90. * 85.).max(m.mem_used).max(m.disk_used) >= 90. {
            Some(RED)
        } else if health.is_some_and(|h| h < 70.) {
            Some(YELLOW)
        } else {
            None
        };
        p.insert(i, t);
        let sub = number(&m.dry["clean_gb"])
            .filter(|v| *v > 0.)
            .map_or_else(|| "남은 용량".into(), |v| format!("정리 가능 {}", gb(v)));
        let mut t = meter(
            &format!("{} 디스크", m.name),
            gb(m.disk_free),
            sub,
            1. - m.disk_used / 100.,
            used(m.disk_used, 80.),
        );
        t.border = (m.disk_used >= 90.).then_some(RED);
        p.insert(i + 5, t);
    }
    for (i, d) in [4, 9].into_iter().zip(list(&cfg["external_drives"])) {
        let machine = text(&d["machine"]);
        let name = text(&d["volume"]);
        let found = ms
            .iter()
            .find(|m| m.name == machine)
            .and_then(|m| m.volumes.iter().find(|v| v.name == name));
        let t = if let Some(v) = found {
            let ratio = v.free / v.total;
            let mut t = meter(
                name,
                gb(v.free),
                format!("{machine} · {}", gb(v.total)),
                ratio,
                used((1. - ratio) * 100., 80.),
            );
            t.border = (ratio <= 0.1).then_some(RED);
            t
        } else {
            let mut t = tile(name, "분리됨", machine, RED);
            t.border = Some(RED);
            t
        };
        p.insert(i, t);
    }
    p
}
pub fn detail(m: &Machine, armed: Option<Action>) -> Tiles {
    let mut p = blank();
    if !m.online {
        p.insert(0, offline(m));
        return p;
    }
    let health = m.health_score();
    p.insert(
        0,
        if let Some(h) = health {
            let color = if h >= 80. {
                GREEN
            } else if h >= 60. {
                YELLOW
            } else {
                RED
            };
            let mut t = meter(
                &format!("{} 건강", m.name),
                h.to_string(),
                text(&m.health["health_score_msg"]).replace("Restart Recommended", "재시작 권장"),
                h / 100.,
                color,
            );
            t.border = Some(color);
            t
        } else {
            tile(&m.name, "-", "Mole 없음", DIM)
        },
    );
    p.insert(
        1,
        meter(
            "CPU",
            format!("{:.0}%", m.cpu),
            m.network_status(),
            m.cpu / 100.,
            used(m.cpu, 70.),
        ),
    );
    p.insert(
        2,
        meter(
            "메모리",
            format!("{:.0}%", m.mem_used),
            format!("{:.0}GB 중", m.mem_gb),
            m.mem_used / 100.,
            used(m.mem_used, 75.),
        ),
    );
    let clean = number(&m.dry["clean_gb"]);
    p.insert(
        3,
        meter(
            "디스크 남음",
            gb(m.disk_free),
            clean.filter(|v| *v > 0.).map_or_else(
                || format!("{:.0}% 사용", m.disk_used),
                |v| format!("캐시 정리 가능 {}", gb(v)),
            ),
            1. - m.disk_used / 100.,
            used(m.disk_used, 80.),
        ),
    );
    if let Some((n, v)) = m.trash {
        p.insert(
            4,
            tile(
                "휴지통",
                if v >= 0.05 {
                    gb(v)
                } else {
                    "비어 있음".into()
                },
                if n >= 0 {
                    format!("{n}개 항목")
                } else {
                    "Mole 측정값".into()
                },
                if v >= 1. { YELLOW } else { DIM },
            ),
        );
    }
    if health.is_none() {
        return p;
    }
    for (i, proc) in list(&m.health["top_processes"]).iter().take(2).enumerate() {
        let name = proc["name"].as_str().unwrap_or("?");
        let alert = list(&m.health["process_alerts"]).iter().any(|a| {
            a["name"]
                .as_str()
                .or_else(|| a["command"].as_str())
                .unwrap_or("?")
                .starts_with(name)
        });
        let mut t = tile(
            format!("CPU {}위", i + 1),
            name,
            format!("{:.0}%", number(&proc["cpu"]).unwrap_or_default()),
            if alert { RED } else { "#7aa2f7" },
        );
        t.border = alert.then_some(RED);
        p.insert(i as u8 + 5, t);
    }
    for (i, action) in Action::ALL.into_iter().enumerate() {
        let (header, title, sub) = match action {
            Action::Clean => (
                "캐시·로그",
                "정리",
                clean.map(gb).unwrap_or_else(|| "길게 2번: 정리".into()),
            ),
            Action::Purge => (
                "빌드 산출물",
                "정리",
                number(&m.dry["purge_gb"]).map_or_else(
                    || "길게 2번: 정리".into(),
                    |v| {
                        format!(
                            "{} · {}개",
                            gb(v),
                            number(&m.dry["purge_items"]).unwrap_or_default()
                        )
                    },
                ),
            ),
            Action::Trash => (
                "휴지통",
                "비우기",
                m.trash.map_or_else(
                    || "길게 2번: 비우기".into(),
                    |(n, v)| {
                        if n >= 0 {
                            format!("{} · {n}개", gb(v))
                        } else {
                            gb(v)
                        }
                    },
                ),
            ),
        };
        let t = if armed == Some(action) {
            let mut t = tile(header, format!("{title}?"), "길게 한 번 더", BG);
            t.bg = RED.into();
            t.fg = BG;
            t
        } else {
            let mut t = tile(header, title, sub, CLEAN_COLOR);
            t.bg = "#1f2233".into();
            t.border = Some(CLEAN_COLOR);
            t
        };
        p.insert(i as u8 + 7, t);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_and_ssh_machine_metrics_health_and_cleanup_tiles() {
        let cfg = val!({"machines":[{"name":"Local","mole":true},{"name":"Studio","ssh":"studio-host","mole":true},{"name":"Away","ssh":"offline"}],
            "external_drives":[{"machine":"Studio","volume":"External Drive"},{"machine":"Away","volume":"Missing"}]});
        let mut m = configured(&cfg);
        assert_eq!(m[0].host(), None);
        assert_eq!(m[1].host(), Some("studio-host"));
        assert_eq!(m[2].host(), Some("offline"));
        let output="34359738368\n23.0\n10\n209715200\n52428800\n1700000000\nnetwork\t12/345K 4/678B\n209715200\t104857600\tExternal Drive";
        for current in &mut m[..2] {
            assert_eq!(current.parse(output), Some(()));
            current.health = val!({"health_score":65,"health_score_msg":"Restart Recommended","top_processes":[{"name":"example","cpu":12}],"process_alerts":[{"command":"example"}]});
            current.dry = val!({"clean_gb":2.0,"purge_gb":5.0,"purge_items":13});
            current.trash = Some((4, 0.7));
        }
        let main = render(&m, &cfg);
        assert_eq!(main[&0].bars[0].3, "23%");
        assert_eq!(main[&1].bars[1].3, "90%");
        for i in [0, 1] {
            let rows = &main[&i].bars;
            assert_eq!(rows[0].0, "CPU");
            assert_eq!(rows[1].0, "메모리");
            assert_eq!(rows[2].0, "디스크");
            assert_eq!(rows[2].3, "75%");
            assert_eq!(rows[3].3, "NET ↓345K/s ↑678B/s");
        }
        assert_eq!(main[&2].title, "OFF");
        assert_eq!(main[&4].title, "100GB");
        assert_eq!(main[&9].title, "분리됨");
        for current in &m[..2] {
            let p = detail(current, Some(Action::Purge));
            assert_eq!(p[&0].title, "65");
            assert_eq!(p[&0].sub, "재시작 권장");
            assert_eq!(p[&1].sub, "NET ↓345K/s ↑678B/s");
            assert_eq!(p[&3].title, "50GB");
            assert_eq!(p[&4].title, "0.7GB");
            assert_eq!(p[&5].border, Some(RED));
            assert_eq!(p[&7].sub, "2.0GB");
            assert_eq!(p[&8].title, "정리?");
            assert_eq!(p[&9].title, "비우기");
        }
        assert_eq!(detail(&m[2], None)[&0].title, "OFF");
    }

    #[test]
    fn network_idle_and_unavailable_are_distinct_without_losing_metrics() {
        let mut m = Machine::default();
        for (sample, expected) in [
            ("network\t0/0B 0/0B", "NET ↓0B/s ↑0B/s"),
            ("network\t1/2M invalid", "NET N/A"),
            ("", "NET N/A"),
        ] {
            m.parse(&format!(
                "34359738368\n23\n10\n100\n25\n1700000000\n{sample}"
            ))
            .unwrap();
            let tiles = detail(&m, None);
            assert_eq!(tiles[&1].title, "23%");
            assert_eq!(tiles[&1].sub, expected);
            assert_eq!(tiles[&2].title, "90%");
            assert_eq!(tiles[&3].sub, "75% 사용");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn network_live_probe_reaches_rendered_monitoring_key() {
        use crate::deck::{Renderer, Wide};
        let mut m = Machine::default();
        m.parse(&output(host(None, PROBE, 25)).unwrap()).unwrap();
        assert!(m.network.is_some());
        let mut tiles = render(&[m], &Value::Null);
        let renderer = Renderer::new().unwrap();
        let icons = renderer.icons(&tiles, &Wide::default()).unwrap();
        tiles.get_mut(&0).unwrap().bars[3].3.clear();
        let without = renderer.icons(&tiles, &Wide::default()).unwrap();
        assert_ne!(icons[&0], without[&0]);
    }

    #[test]
    fn dry_run_parsing_accepts_current_mole_formats() {
        let purge = PURGE
            .captures("Would free approximately: 14.33GB | Items: 61")
            .unwrap();
        let clean = CLEAN.captures("Potential space:  900 MB").unwrap();
        assert_eq!(size(&purge), Some(14.33));
        assert_eq!(&purge[3], "61");
        assert_eq!(size(&clean), Some(900. / 1024.));
    }

    #[test]
    fn an_off_machine_says_why_once_probed() {
        use super::super::ssh::Reason;
        let mut m = Machine {
            name: "Studio".into(),
            ssh: Some("june@studio".into()),
            ..Machine::default()
        };
        assert_eq!((m.state(), m.reason()), ("unknown", None));
        assert_eq!(offline(&m).sub, "연결 안 됨");
        m.checked = true;
        m.reason = Some(Reason::Refused);
        assert_eq!(m.state(), "offline");
        assert_eq!(offline(&m).sub, "원격 로그인 꺼짐");
        m.reason = Some(Reason::KeyNeeded);
        assert_eq!(render(&[m], &serde_json::json!({}))[&0].sub, "키 필요");
    }
}
