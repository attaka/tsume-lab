//! Export the checked-in Phase 0 measurements for a sandboxed Space page.
#[allow(dead_code)]
mod gui {
    include!("../src/analysis.rs");
    pub fn frame(out: &mut String, board: &Board, last: &str) {
        board_html(out, board, last);
    }
}
use rust_tsume::{
    board::{Board, Move},
    movegen::{checking_moves, legal_moves},
};
use serde_json::Value;
use std::fmt::Write;

fn export() -> String {
    let data: Value = serde_json::from_str(include_str!("../docs/phase0-results.json")).unwrap();
    let mut out = include_str!("space.html").to_string();
    for name in ["toybox_01", "z076", "z147"] {
        let r = &data[name];
        let p = &r["proof"];
        let pv = r["search_pv"].as_array().unwrap();
        let mut b = Board::from_sfen(r["root_sfen"].as_str().unwrap()).unwrap();
        write!(out, "<article class='{name}'>").unwrap();
        if p.is_object() {
            assert_eq!(r["forced_mate"], "proved");
            assert_eq!(p["pv"], r["search_pv"]);
            write!(out,"<strong>強制詰みを確認　{}手以内</strong><p>探索 PV と検査済みの代表手順は一致。全最善手の列挙は未実施です。</p>",p["upper_bound"]).unwrap();
        } else {
            assert_eq!(r["forced_mate"], "unknown");
            assert_eq!(r["stop_reason"], "history_check_stopped:NodeBudget");
            assert_eq!(
                data["z147_extended"]["stop_reason"],
                "history_check_stopped:Deadline"
            );
            write!(out,"<strong class='warn'>強制詰みは未確定</strong><p>探索 PV は{}手。履歴検査が10万ノードで停止し、延長時も10秒で時間切れ。証明済み手順はありません。</p>",pv.len()).unwrap();
        }
        for i in 0..=pv.len() {
            let last = if i == 0 {
                ""
            } else {
                pv[i - 1].as_str().unwrap()
            };
            let moves = if i % 2 == 0 {
                checking_moves(&b)
            } else {
                legal_moves(&b)
            };
            let id = format!("{name}-{i}");
            write!(
                out,
                "<input type=radio name='{name}' id='{id}' {}><section class='frame'><nav>",
                if i == 0 { "checked" } else { "" }
            )
            .unwrap();
            for (j, t) in [
                (0, "初形"),
                (i.saturating_sub(1), "戻る"),
                ((i + 1).min(pv.len()), "次の手"),
                (pv.len(), "末尾"),
            ] {
                write!(out, "<label for='{name}-{j}'>{t}</label>").unwrap();
            }
            write!(out, "</nav><h3>{i} / {} 手　{last}</h3>", pv.len()).unwrap();
            gui::frame(&mut out, &b, last);
            write!(
                out,
                "<details><summary>SFEN ・ {}（{}）</summary><code>{}</code><p>",
                if i % 2 == 0 { "王手" } else { "合法応手" },
                moves.len(),
                b.to_sfen()
            )
            .unwrap();
            for m in &moves {
                let token = m.to_usi();
                write!(out, "<b>{token}</b> ").unwrap();
                if i % 2 == 1 && p.is_object() {
                    let d = p["defenses"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|d| d["ply"] == i + 1 && d["reply"] == token)
                        .unwrap();
                    write!(out, "残り{}手以内<br>", d["remaining_upper_bound"]).unwrap();
                }
            }
            out.push_str("</p></details><div class='line'><small>探索 PV</small>");
            for (k, m) in pv.iter().enumerate() {
                write!(
                    out,
                    "<label for='{name}-{}' class='{}'>{}</label>",
                    k + 1,
                    if i == k + 1 { "active" } else { "" },
                    m.as_str().unwrap()
                )
                .unwrap();
            }
            out.push_str("</div></section>");
            if let Some(token) = pv.get(i) {
                let m = Move::from_usi(token.as_str().unwrap()).unwrap();
                assert!(moves.contains(&m));
                b = b.apply(m);
            }
        }
        write!(
            out,
            "<footer>探索 {:.2} ms　検査 {:.2} ms　RT {:.7}</footer></article>",
            r["search_us"].as_f64().unwrap() / 1000.,
            r["verification_us"].as_f64().unwrap() / 1000.,
            r["rt_commit"].as_str().unwrap()
        )
        .unwrap();
    }
    out.push_str("</main>");
    out
}
fn main() {
    print!("{}", export());
}
#[test]
fn replay() {
    let html = export();
    assert_eq!(html.matches("class='frame'").count(), 44);
    assert_eq!(html.matches("残り").count(), 41);
    assert!(html.len() < 1048576);
    assert!(!html.contains("localhost"));
}
