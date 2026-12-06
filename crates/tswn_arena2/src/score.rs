//! 固定 10000 场的 2.0 实力评分：受测队按原版评分布局迎战逐轮生成的数字 profile。
use crate::{Character, NameBoost, battle::Battle};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// 与原版评分一致的样本局数。
pub const SCORE_TOTAL: usize = 10_000;
/// 陪测 profile 的数字名字起点，沿用原版常量。
pub const PROFILE_START: u32 = 33_554_431;
const MAX_ROUNDS: u32 = 100_000;
/// 预构造角色评分时陪测 profile 对齐到受测者的战斗属性档位。
/// 名字派生 profile 自身只有约 50 点七维；不补齐时 90 属性受测者即使空手也接近 75% 胜率。
const TIER_MATCH: f64 = 0.58;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoreSkillFrequency {
    pub message: String,
    pub count: u64,
    pub frequency: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoreProgress {
    pub completed: usize,
    pub total: usize,
    pub wins: usize,
    pub score: f64,
    pub truncated: usize,
    pub done: bool,
    pub skills: Vec<ScoreSkillFrequency>,
}

/// 逐场推进的评分会话；只保留累计结果，不保存回放。
pub struct ScoreSession {
    subjects: Vec<Character>,
    enhanced: bool,
    /// 预构造角色评分时把陪测 profile 对齐到受测者档位；名字评分保持原版 profile。
    tier_match: bool,
    completed: usize,
    wins: usize,
    truncated: usize,
    skills: BTreeMap<String, u64>,
    failure: Option<String>,
}

/// 重复二人组按 1 人计，其余取目标组长度。
fn targets_per_round(subjects: &[Character]) -> usize {
    if subjects.len() == 2 && subjects[0].raw == subjects[1].raw {
        1
    } else {
        subjects.len()
    }
}

/// 重复二人组 1 个 profile，单人 3 个，其余与目标数相同。
fn profiles_per_round(subjects: &[Character]) -> usize {
    if subjects.len() == 2 && subjects[0].raw == subjects[1].raw {
        1
    } else if subjects.len() == 1 {
        3
    } else {
        subjects.len()
    }
}

impl ScoreSession {
    /// 接收剥掉网页指令后的单队文本；强化只切换陪测 profile 的加强方式。
    pub fn new(raw: &str, enhanced: bool) -> Result<Self, String> {
        let raw = raw.replace("\r\n", "\n").replace('\r', "\n");
        let targets = raw.trim().lines().map(str::trim_end).map(str::to_owned).collect::<Vec<_>>();
        if targets.is_empty()
            || targets.iter().any(|name| {
                name.trim().is_empty()
                    || matches!(name.trim(), "!" | "!test!")
                    || name.trim_start().get(..5).is_some_and(|prefix| prefix.eq_ignore_ascii_case("seed:"))
            })
        {
            return Err("评分需要一组名字；不能分队或指定 seed。".into());
        }
        if targets.len() > 128 {
            return Err("评分最多128个名字".into());
        }
        let subjects = targets.iter().map(|name| Character::from_name(name)).collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            subjects,
            enhanced,
            tier_match: false,
            completed: 0,
            wins: 0,
            truncated: 0,
            skills: BTreeMap::new(),
            failure: None,
        })
    }

    /// 直接用已构造的角色评分，属性与技能不受名字派生限制；陪测 profile 仍按名字生成。
    pub fn from_characters(subjects: Vec<Character>, enhanced: bool) -> Result<Self, String> {
        if subjects.is_empty() || subjects.iter().any(|subject| subject.raw.trim().is_empty()) {
            return Err("评分需要至少一个受测角色".into());
        }
        if subjects.len() > 128 {
            return Err("评分最多128个名字".into());
        }
        Ok(Self {
            subjects,
            enhanced,
            tier_match: true,
            completed: 0,
            wins: 0,
            truncated: 0,
            skills: BTreeMap::new(),
            failure: None,
        })
    }

    /// 推进至多 batch 场；完成后不再推进，失败后不再继续本批评分。
    pub fn step(&mut self, batch: usize) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let end = self.completed.saturating_add(batch).min(SCORE_TOTAL);
        while self.completed < end {
            if let Err(error) = self.step_match() {
                self.failure = Some(error.clone());
                return Err(error);
            }
        }
        Ok(())
    }

    /// 按当前完成局数生成陪测 profile，打完一场后累计胜利、截断与受测本体动作频率。
    fn step_match(&mut self) -> Result<(), String> {
        let (groups, subject_raws) = self.build_layout(self.completed)?;
        let mut battle = Battle::from_characters(groups, "", MAX_ROUNDS)?;
        // 评分默认关闭天气：环境随机不参与实力评分。
        battle.weather_plan.periods.clear();
        let subject_team = battle
            .group_origins
            .iter()
            .position(|&origin| origin == 0)
            .ok_or("受测队伍在规范化后丢失")?;
        let subject_ids: BTreeSet<usize> = battle
            .members
            .iter()
            .enumerate()
            .filter(|(_, member)| {
                member.team_index == subject_team && subject_raws.iter().any(|raw| *raw == member.character.raw)
            })
            .map(|(id, _)| id)
            .collect();
        let mut truncated = false;
        while let Some(step) = battle.step()? {
            for event in &step.events {
                // 只统计受测本体自己的非伤害动作；陪测同队角色与敌方伤害不计入。
                if event.damage.is_none() && event.caster == event.subject && subject_ids.contains(&event.caster) {
                    let raw = &battle.members[event.subject].character.raw;
                    let message = event.text.strip_prefix(raw.as_str()).unwrap_or(&event.text).trim();
                    if !message.is_empty() {
                        *self.skills.entry(message.to_owned()).or_default() += 1;
                    }
                }
            }
            truncated = step.truncated;
        }
        self.truncated += usize::from(truncated);
        if battle.winner_team() == Some(subject_team) {
            self.wins += 1;
        }
        self.completed += 1;
        Ok(())
    }

    /// 预构造评分的陪测对手对齐到受测者同档：七维均值按 `TIER_MATCH` 缩放，
    /// 体力与势直接取受测者基准；保留各 profile 自身的属性分布与名字派生技能。
    fn match_tier(&self, profile: &mut Character) {
        let reference = &self.subjects[0];
        let subject_mean = reference.attrs[..7].iter().sum::<u32>() as f64 / 7.0;
        let profile_mean = profile.attrs[..7].iter().sum::<u32>() as f64 / 7.0;
        if profile_mean <= 0.0 {
            return;
        }
        let factor = subject_mean * TIER_MATCH / profile_mean;
        for value in &mut profile.attrs[..7] {
            *value = ((f64::from(*value)) * factor).round().max(1.0) as u32;
        }
        profile.attrs[8] = reference.attrs[8];
        profile.hp = profile.attrs[8] as i32;
        profile.momentum = reference.momentum;
    }

    /// 第 `round` 场的分队布局与受测本体 raw 列表；陪测 profile 每场整体更换数字名字。
    fn build_layout(&self, round: usize) -> Result<(Vec<Vec<Character>>, Vec<String>), String> {
        let tracked = targets_per_round(&self.subjects);
        let profile_count = profiles_per_round(&self.subjects);
        let (modifier, boost) = if self.enhanced {
            ("!", NameBoost::TestEx)
        } else {
            ("\u{0002}", NameBoost::Test1)
        };
        let base = PROFILE_START as usize + round * profile_count;
        let profiles = (0..profile_count)
            .map(|offset| {
                let raw = format!("{}@{}", base + offset, modifier);
                Character::from_name_with_boost(&raw, Some(boost))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let profiles = if self.tier_match {
            profiles.into_iter().map(|mut profile| { self.match_tier(&mut profile); profile }).collect()
        } else {
            profiles
        };
        let subject_raws = self.subjects.iter().take(tracked).map(|c| c.raw.clone()).collect();
        let groups = if self.subjects.len() == 1 {
            vec![vec![self.subjects[0].clone(), profiles[0].clone()], profiles[1..].to_vec()]
        } else if self.subjects.len() == 2 && self.subjects[0].raw == self.subjects[1].raw {
            vec![vec![self.subjects[0].clone()], vec![profiles[0].clone()]]
        } else {
            vec![self.subjects.clone(), profiles]
        };
        Ok((groups, subject_raws))
    }

    /// 评分与频率以已完成局数为分母。
    pub fn progress(&self) -> ScoreProgress {
        let denominator = self.completed.max(1) as f64;
        ScoreProgress {
            completed: self.completed,
            total: SCORE_TOTAL,
            wins: self.wins,
            score: self.wins as f64 * 10_000.0 / denominator,
            truncated: self.truncated,
            done: self.completed == SCORE_TOTAL,
            skills: self
                .skills
                .iter()
                .map(|(message, &count)| ScoreSkillFrequency {
                    message: message.clone(),
                    count,
                    frequency: count as f64 * 100.0 / denominator,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_session_is_deterministic_and_accumulates() {
        let mut first = ScoreSession::new("alpha", false).unwrap();
        let mut second = ScoreSession::new("alpha", false).unwrap();
        first.step(0).unwrap();
        assert_eq!(first.progress().completed, 0);
        for batch in [3, 5, 7] {
            first.step(batch).unwrap();
            second.step(batch).unwrap();
            assert_eq!(first.progress(), second.progress());
        }
        let progress = first.progress();
        assert_eq!(progress.completed, 15);
        assert!(!progress.done);
        assert_eq!(progress.score, progress.wins as f64 * 10_000.0 / 15.0);
        for skill in &progress.skills {
            assert_eq!(skill.frequency, skill.count as f64 * 100.0 / 15.0);
        }
    }

    #[test]
    fn score_session_handles_duel_and_team_layouts() {
        for raw in ["alpha", "alpha\nalpha", "alpha\nbeta"] {
            for enhanced in [false, true] {
                let mut session = ScoreSession::new(raw, enhanced).unwrap();
                session.step(2).unwrap();
                assert_eq!(session.progress().completed, 2, "{raw:?} enhanced={enhanced}");
            }
        }
    }

    #[test]
    fn score_session_accepts_prebuilt_characters() {
        let mut subject = Character::from_name("matrix@test").unwrap();
        for slot in 0..crate::skills::SKILL_CAPACITY {
            subject.skills.set_level(slot, 0);
        }
        subject.skills.set_level(0, 104);
        for value in &mut subject.attrs[..7] {
            *value = 90;
        }
        subject.attrs[7] = 200;
        subject.attrs[8] = 360;
        subject.momentum = 200;
        subject.hp = 360;
        for (subjects, enhanced) in [
            (vec![subject.clone()], false),
            (vec![subject.clone()], true),
            (vec![subject.clone(), subject.clone()], false),
        ] {
            let mut session = ScoreSession::from_characters(subjects, enhanced).unwrap();
            session.step(2).unwrap();
            let progress = session.progress();
            assert_eq!(progress.completed, 2);
            assert_eq!(progress.score, progress.wins as f64 * 10_000.0 / 2.0);
        }
        assert!(ScoreSession::from_characters(Vec::new(), false).is_err());
    }

    #[test]
    fn score_session_rejects_teams_and_directives() {
        for raw in [
            "",
            "alpha\n \nbeta",
            "alpha\n\nseed:123",
            "alpha\nSEED:123",
            "!test!\nalpha",
            "!\nalpha",
        ] {
            assert!(ScoreSession::new(raw, false).is_err(), "{raw:?}");
        }
    }
}
