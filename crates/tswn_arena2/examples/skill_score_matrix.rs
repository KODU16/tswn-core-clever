//! 固定 90 属性 / 360 HP / 200 势、仅保留单项技能熟练度 104 的四项评分矩阵。
use std::sync::Mutex;
use std::thread;
use tswn_arena2::{
    Character,
    score::{SCORE_TOTAL, ScoreSession},
    skills,
};

const MODES: [(&str, bool, bool); 4] = [
    ("普通评分", false, false),
    ("普通单挑", false, true),
    ("强化评分", true, false),
    ("强化单挑", true, true),
];

fn subject(id: usize) -> Character {
    let mut character = Character::from_name("score-matrix@matrix").unwrap();
    character.raw = format!("技能{id}@矩阵");
    character.name = skills::NAMES[id].to_owned();
    character.team = "矩阵".to_owned();
    for value in &mut character.attrs[..7] {
        *value = 90;
    }
    character.attrs[7] = 200;
    character.attrs[8] = 360;
    character.momentum = 200;
    character.hp = 360;
    character.weapon = None;
    for slot in 0..skills::SKILL_CAPACITY {
        character.skills.set_level(slot, 0);
    }
    character.skills.set_level(id, 104);
    character
}

fn run(id: usize, enhanced: bool, duel: bool) -> f64 {
    let character = subject(id);
    let mut subjects = vec![character.clone()];
    if duel {
        subjects.push(character);
    }
    let mut session = ScoreSession::from_characters(subjects, enhanced).unwrap();
    session.step(SCORE_TOTAL).unwrap();
    session.progress().score
}

fn main() {
    let jobs = (0..skills::NAMES.len())
        .flat_map(|id| (0..MODES.len()).map(move |mode| (id, mode)))
        .collect::<Vec<_>>();
    let threads = thread::available_parallelism().map_or(8, |count| count.get()).min(24).min(jobs.len());
    let queue = Mutex::new(jobs.into_iter());
    let results = Mutex::new(Vec::with_capacity(skills::NAMES.len() * MODES.len()));
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let Some((id, mode)) = queue.lock().unwrap().next() else {
                        break;
                    };
                    let (_, enhanced, duel) = MODES[mode];
                    let score = run(id, enhanced, duel);
                    results.lock().unwrap().push((id, mode, score));
                }
            });
        }
    });

    let mut table = results.into_inner().unwrap();
    table.sort_by_key(|&(id, mode, _)| (id, mode));
    println!("| 编号 | 技能 | 类型 | 普通评分 | 普通单挑 | 强化评分 | 强化单挑 |");
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    for id in 0..skills::NAMES.len() {
        let kind = if skills::is_active(id) {
            "主动"
        } else if skills::implemented(id) {
            "被动"
        } else {
            "未接入"
        };
        let cells = (0..MODES.len())
            .map(|mode| {
                let score = table.iter().find(|&&(skill, slot, _)| skill == id && slot == mode).unwrap().2;
                format!("{score:.2}")
            })
            .collect::<Vec<_>>()
            .join(" | ");
        println!("| {id} | {} | {kind} | {cells} |", skills::NAMES[id]);
    }
}
