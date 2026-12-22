use super::rows::{flag, get, list, text};
use eravon_literals::json::Out;

const KEPT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    pub stamp: u64,
    pub entered: Option<Entered>,
    pub ticked: Vec<(String, u64)>,
    pub stepped: Vec<(String, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entered {
    pub id: String,
    pub mine: bool,
    pub stamp: u64,
}

struct Row {
    id: String,
    mine: bool,
    sending: bool,
    landed: bool,
    step: String,
}

fn rows_of(o: &Out) -> Vec<Row> {
    list(o, "messages")
        .iter()
        .filter(|m| text(m, "kind") != "system" && !text(m, "id").is_empty())
        .map(|m| {
            let d = get(m, "delivery").cloned().unwrap_or(Out::Null);
            let to = list(&d, "to");
            Row {
                id: text(m, "id"),
                mine: get(m, "from").is_some_and(|f| flag(f, "me")),
                sending: flag(&d, "sending"),
                landed: to.iter().any(|r| matches!(text(r, "state").as_str(), "delivered" | "received")),
                step: get(m, "evidence").map(|e| text(e, "state")).unwrap_or_default(),
            }
        })
        .collect()
}

fn same_place(a: &Out, b: &Out) -> bool {
    text(a, "instance").eq_ignore_ascii_case(&text(b, "instance")) && text(a, "line") == text(b, "line")
}

impl Motion {
    pub fn enters(&mut self, id: &str) {
        if moves() {
            self.stamp += 1;
            self.entered = Some(Entered { id: id.to_string(), mine: true, stamp: self.stamp });
        }
    }

    pub fn already(&mut self, shown: &[String]) {
        self.entered.take_if(|e| shown.contains(&e.id));
    }

    pub fn after(&mut self, was: Option<&Out>, now: &Out) {
        let Some(was) = was.filter(|w| moves() && same_place(w, now)) else {
            self.entered = None;
            self.ticked.clear();
            self.stepped.clear();
            return;
        };
        let before = rows_of(was);
        let after = rows_of(now);
        if let Some(r) = after.iter().rev().find(|r| !before.iter().any(|b| b.id == r.id)) {
            self.stamp += 1;
            self.entered = Some(Entered { id: r.id.clone(), mine: r.mine, stamp: self.stamp });
        }
        for r in &after {
            let Some(b) = before.iter().find(|b| b.id == r.id) else { continue };
            if r.mine && b.sending && !r.sending && r.landed {
                self.stamp += 1;
                self.ticked.push((r.id.clone(), self.stamp));
            }
            if !r.step.is_empty() && !b.step.is_empty() && r.step != b.step {
                self.stamp += 1;
                self.stepped.push((r.id.clone(), self.stamp));
            }
        }
        let keep = |v: &mut Vec<(String, u64)>| {
            v.retain(|(id, _)| after.iter().any(|r| r.id == *id));
            let over = v.len().saturating_sub(KEPT);
            v.drain(..over);
        };
        keep(&mut self.ticked);
        keep(&mut self.stepped);
    }

    pub fn out(&self) -> Out {
        let pairs = |v: &[(String, u64)]| Out::A(v.iter().map(|(id, s)| Out::O(vec![("id", Out::S(id.clone())), ("stamp", Out::N(*s))])).collect());
        let curve = |c: eravon_ui::motion::Curve| Out::A((0..=SAMPLES).map(|i| Out::N(milli(c.at(i as f32 / SAMPLES as f32)))).collect());
        Out::O(vec![
            ("easeMilli", curve(eravon_ui::motion::Curve::Ease)),
            ("entered", self.entered.as_ref().map_or(Out::Null, |e| Out::O(vec![("id", Out::S(e.id.clone())), ("mine", Out::B(e.mine)), ("stamp", Out::N(e.stamp))]))),
            ("fastMs", Out::N(ms(eravon_ui::tokens::FAST))),
            ("midMs", Out::N(ms(eravon_ui::tokens::MID))),
            ("slowMs", Out::N(ms(eravon_ui::tokens::SLOW))),
            ("springMilli", curve(eravon_ui::motion::Curve::Spring)),
            ("stepped", pairs(&self.stepped)),
            ("ticked", pairs(&self.ticked)),
        ])
    }
}

pub const SAMPLES: u32 = 32;

fn moves() -> bool {
    true
}


fn ms(secs: f32) -> u64 {
    (secs * 1000.0).round() as u64
}

fn milli(v: f32) -> u64 {
    ((v * 1000.0).round().max(0.0)) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: &str, mine: bool, sending: bool, state: &str) -> Out {
        Out::O(vec![
            ("delivery", Out::O(vec![("sending", Out::B(sending)), ("to", Out::A(vec![Out::O(vec![("state", Out::S(state.into()))])]))])),
            ("from", Out::O(vec![("me", Out::B(mine))])),
            ("id", Out::S(id.into())),
            ("kind", Out::S("text".into())),
        ])
    }

    fn page(rows: Vec<Out>) -> Out {
        Out::O(vec![("instance", Out::S("0xab".into())), ("line", Out::S("all".into())), ("messages", Out::A(rows))])
    }

    #[test]
    fn a_letter_entered_moves_once_and_its_landing_only_turns_its_mark() {
        let mut m = Motion::default();
        let first = page(vec![msg("a", false, false, "")]);
        m.after(None, &first);
        assert_eq!(m.entered, None, "victim: one who opens an order and sees every old letter bounce in");
        let sent = page(vec![msg("a", false, false, ""), msg("b", true, true, "sending")]);
        m.after(Some(&first), &sent);
        let e = m.entered.clone().expect("the letter just sent enters");
        assert_eq!((e.id.as_str(), e.mine), ("b", true));
        let landed = page(vec![msg("a", false, false, ""), msg("b", true, false, "delivered")]);
        m.after(Some(&sent), &landed);
        assert_eq!(m.entered.as_ref().map(|x| x.stamp), Some(e.stamp), "victim: one whose own letter bounces a second time when it lands");
        assert_eq!(m.ticked.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), vec!["b"], "the landing turns the mark");
        let again = page(vec![msg("a", false, false, ""), msg("b", true, true, "sending")]);
        m.after(Some(&landed), &again);
        assert_eq!(m.entered.as_ref().map(|x| x.stamp), Some(e.stamp), "a resend only turns the row's mark back");
    }

    #[test]
    fn several_letters_at_once_move_only_the_last() {
        let mut m = Motion::default();
        let was = page(vec![msg("a", false, false, "")]);
        m.after(Some(&was), &page(vec![msg("a", false, false, ""), msg("b", false, false, ""), msg("c", false, false, ""), msg("d", false, false, "")]));
        assert_eq!(m.entered.map(|e| e.id), Some("d".to_string()), "victim: one who unlocks to three letters bouncing in a queue");
    }

    #[test]
    fn the_phone_reads_the_same_curves_and_beats_the_desk_draws() {
        let o = Motion::default().out();
        let spring = list(&o, "springMilli");
        assert_eq!(spring.len(), SAMPLES as usize + 1);
        let peak = spring.iter().map(|v| if let Out::N(n) = v { *n } else { 0 }).max().unwrap_or(0);
        assert!(peak > 1000, "the spring overshoots as the kit's does: peak {peak}");
        assert_eq!(super::super::rows::num(&o, "midMs"), ms(eravon_ui::tokens::MID));
    }
}
