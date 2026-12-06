//! 100 个随机 `@!` 角色在四种评分口径下的分布统计（固定 seed，可复现）。
use std::sync::Mutex;
use std::thread;
use std::time::Instant;
use tswn_arena2::{
    Character,
    rng::Random,
    score::{SCORE_TOTAL, ScoreSession},
};

const NAME_COUNT: usize = 100;
const MODES: [(&str, bool, bool); 4] = [
    ("普通评分", false, false),
    ("普通单挑", false, true),
    ("强化评分", true, false),
    ("强化单挑", true, true),
];

fn random_names() -> Vec<String> {
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = Random::new(b"arena2:random-score-names:v1");
    let mut names = Vec::with_capacity(NAME_COUNT);
    let mut seen = std::collections::BTreeSet::new();
    while names.len() < NAME_COUNT {
        let len = 3 + usize::from(rng.byte()) % 14;
        let name: String = (0..len).map(|_| char::from(CHARSET[usize::from(rng.byte()) % CHARSET.len()])).collect();
        if seen.insert(name.clone()) {
            names.push(format!("{name}@!"));
        }
    }
    names
}

fn score(raw: &str, enhanced: bool, duel: bool) -> f64 {
    let input = if duel { format!("{raw}\n{raw}") } else { raw.to_owned() };
    let mut session = ScoreSession::new(&input, enhanced).unwrap();
    session.step(SCORE_TOTAL).unwrap();
    session.progress().score
}

struct Stats {
    mean: f64,
    std: f64,
    min: f64,
    p10: f64,
    p25: f64,
    median: f64,
    p75: f64,
    p90: f64,
    max: f64,
}

fn stats(values: &mut [f64]) -> Stats {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = values.len();
    let mean = values.iter().sum::<f64>() / n as f64;
    let variance = values.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / n as f64;
    let at = |percent: f64| values[((percent / 100.0) * (n as f64 - 1.0)).round() as usize];
    Stats {
        mean,
        std: variance.sqrt(),
        min: values[0],
        p10: at(10.0),
        p25: at(25.0),
        median: at(50.0),
        p75: at(75.0),
        p90: at(90.0),
        max: values[n - 1],
    }
}

fn main() {
    let started = Instant::now();
    let names = random_names();
    let characters = names.iter().map(|raw| Character::from_name(raw).unwrap()).collect::<Vec<_>>();

    let jobs = (0..NAME_COUNT)
        .flat_map(|index| (0..MODES.len()).map(move |mode| (index, mode)))
        .collect::<Vec<_>>();
    let threads = thread::available_parallelism().map_or(8, |count| count.get()).min(24).min(jobs.len());
    let queue = Mutex::new(jobs.into_iter());
    let results = Mutex::new(Vec::with_capacity(NAME_COUNT * MODES.len()));
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let Some((index, mode)) = queue.lock().unwrap().next() else {
                        break;
                    };
                    let (_, enhanced, duel) = MODES[mode];
                    let score = score(&names[index], enhanced, duel);
                    results.lock().unwrap().push((index, mode, score));
                }
            });
        }
    });
    let mut table = results.into_inner().unwrap();
    table.sort_by_key(|&(index, mode, _)| (index, mode));
    let elapsed = started.elapsed().as_secs_f64();

    println!(
        "样本：{NAME_COUNT} 个随机名字（seed arena2:random-score-names:v1，长度 3–16，字符 a–z/A–Z/0–9），每个名字带 `@!` 并分别打四种评分，各 10000 场；总计 {} 场。",
        NAME_COUNT * MODES.len() * SCORE_TOTAL
    );
    println!("用时：{elapsed:.1} 秒，{threads} 线程。\n");

    let mut mode_values = Vec::new();
    for mode in 0..MODES.len() {
        mode_values.push(
            table
                .iter()
                .filter(|&&(_, slot, _)| slot == mode)
                .map(|&(_, _, value)| value)
                .collect::<Vec<_>>(),
        );
    }

    println!("## 各口径分布（分位数为最近秩）\n");
    println!("| 口径 | 均值 | 标准差 | 最小 | P10 | P25 | 中位 | P75 | P90 | 最大 |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for (mode, (label, _, _)) in MODES.iter().enumerate() {
        let summary = stats(&mut mode_values[mode]);
        println!(
            "| {label} | {:.1} | {:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} |",
            summary.mean,
            summary.std,
            summary.min,
            summary.p10,
            summary.p25,
            summary.median,
            summary.p75,
            summary.p90,
            summary.max
        );
    }

    println!("\n## 直方图（500 分一档）\n");
    println!("| 分数区间 | 普通评分 | 普通单挑 | 强化评分 | 强化单挑 |");
    println!("| --- | --- | --- | --- | --- |");
    for bucket in 0..20 {
        let low = bucket * 500;
        let mut counts = [0usize; 4];
        for (mode, values) in mode_values.iter().enumerate() {
            counts[mode] = values.iter().filter(|&&value| (value as usize / 500).min(19) == bucket).count();
        }
        if counts.iter().all(|&count| count == 0) {
            continue;
        }
        println!(
            "| {low}–{} | {} | {} | {} | {}",
            low + 499,
            counts[0],
            counts[1],
            counts[2],
            counts[3]
        );
    }

    println!("\n## 逐名字明细\n");
    println!("| # | 名字 | 七围均值 | 势 | HP | 技能数 | 熟练度合计 | 普通评分 | 普通单挑 | 强化评分 | 强化单挑 |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for index in 0..NAME_COUNT {
        let character = &characters[index];
        let attr_mean = character.attrs[..7].iter().sum::<u32>() as f64 / 7.0;
        let skill_count = character.skills.levels().iter().filter(|&&level| level > 0).count();
        let proficiency = character.skills.levels().iter().sum::<u32>();
        let cells = (0..MODES.len())
            .map(|mode| {
                let value = table.iter().find(|&&(slot, slot_mode, _)| slot == index && slot_mode == mode).unwrap().2;
                format!("{value:.0}")
            })
            .collect::<Vec<_>>()
            .join(" | ");
        println!(
            "| {index} | {} | {attr_mean:.1} | {} | {} | {skill_count} | {proficiency} | {cells} |",
            character.name, character.momentum, character.hp
        );
    }
}
