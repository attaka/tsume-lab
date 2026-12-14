use rust_tsume::{
    board::Board,
    piece::{Color, HandKind, PieceKind},
};
use serde_json::Value;
use std::{fmt::Write, fs, path::Path};

const REPORTS: &[&str] = &["toybox_01", "z076", "z147"];
const UNKNOWN: &str = "Unknown";

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn label(value: &Value) -> String {
    match value {
        Value::Null => UNKNOWN.into(),
        Value::String(s) => escape(s),
        Value::Array(values) if values.is_empty() => "なし".into(),
        Value::Array(values) => values.iter().map(label).collect::<Vec<_>>().join(" "),
        _ => escape(&value.to_string()),
    }
}

fn score(value: &Value) -> String {
    match items(value) {
        [plies, bit] => format!("({}, {})", label(plies), label(bit)),
        _ => UNKNOWN.into(),
    }
}

fn status(value: &Value, yes: &str, no: &str) -> String {
    match value.as_bool() {
        Some(true) => yes.into(),
        Some(false) => no.into(),
        None => label(value),
    }
}

fn piece_name(kind: PieceKind) -> &'static str {
    use PieceKind::*;
    match kind {
        Pawn => "歩",
        Lance => "香",
        Knight => "桂",
        Silver => "銀",
        Gold => "金",
        Bishop => "角",
        Rook => "飛",
        King => "玉",
        Tokin => "と",
        PromotedLance => "杏",
        PromotedKnight => "圭",
        PromotedSilver => "全",
        Horse => "馬",
        Dragon => "龍",
    }
}

fn board_html(out: &mut String, board: &Board, previous: &str) {
    // USI moves begin with either an origin square or a two-byte drop prefix.
    let from = previous.get(..2);
    let to = previous.get(2..4);
    out.push_str(r#"<div class="position-display"><div class="board" role="table" aria-label="将棋盤"><div class="board-row files" role="row">"#);
    for file in (1..=9).rev() {
        write!(
            out,
            "<span class='coordinate' role='columnheader'>{file}</span>"
        )
        .unwrap();
    }
    out.push_str("</div>");
    for (rank, row) in board.squares.chunks_exact(9).enumerate() {
        let rank = (b'a' + rank as u8) as char;
        out.push_str("<div class='board-row' role='row'>");
        for (column, piece) in row.iter().enumerate() {
            let square = format!("{}{rank}", 9 - column);
            let highlight = if Some(square.as_str()) == to {
                " to"
            } else if Some(square.as_str()) == from {
                " from"
            } else {
                ""
            };
            write!(out, "<div class='square{highlight}' role='cell'").unwrap();
            if let Some(piece) = piece {
                let (side, name) = if piece.color == Color::Black {
                    ("b", "先手")
                } else {
                    ("w", "後手")
                };
                let promoted = if piece.kind.index() >= PieceKind::Tokin.index() {
                    " promoted"
                } else {
                    ""
                };
                let piece = piece_name(piece.kind);
                write!(out, " aria-label='{square} {name}の{piece}'><span class='piece {side}{promoted}' aria-hidden='true'>{piece}</span>").unwrap();
            } else {
                write!(out, " aria-label='{square} 空き'>").unwrap();
            }
            out.push_str("</div>");
        }
        write!(
            out,
            "<span class='coordinate rank' role='rowheader'>{rank}</span></div>"
        )
        .unwrap();
    }
    out.push_str("</div><div class='hands'>");
    for (color, name) in [(Color::White, "☖ 後手"), (Color::Black, "☗ 先手")] {
        write!(out, "<section class='hand'><h3>{name}の持駒</h3><ul>").unwrap();
        let hand = board.hand(color);
        for kind in HandKind::ALL {
            let count = hand[kind as usize];
            if count != 0 {
                write!(
                    out,
                    "<li class='hand-piece'>{} × {count}</li>",
                    piece_name(kind.to_piece_kind())
                )
                .unwrap();
            }
        }
        if hand.iter().all(|&count| count == 0) {
            out.push_str("<li>なし</li>");
        }
        out.push_str("</ul></section>");
    }
    out.push_str("</div></div>");
}

fn shell(content: &str) -> String {
    let (head, rest) = include_str!("../index.html")
        .split_once("<!-- manual-start -->")
        .unwrap();
    let (_, tail) = rest.split_once("<!-- manual-end -->").unwrap();
    let head = head
        .replace("局面検証 | tsume-lab", "作品の認証 | tsume-lab")
        .replace("<script type=\"module\" src=\"/app.js\"></script>", "");
    format!("{head}{content}{tail}")
}

fn report_tabs(out: &mut String, selected: &str) {
    out.push_str("<nav class='analysis-links' aria-label='作品'>");
    for name in REPORTS {
        let current = if *name == selected {
            " aria-current='page'"
        } else {
            ""
        };
        write!(out, "<a href='/analysis/{name}'{current}>{name}</a>").unwrap();
    }
    out.push_str("<a href='/'>手入力に戻る</a></nav>");
}

fn rows(out: &mut String, frame: &Value) {
    let legal = items(&frame["legal"]);
    let comparison = &frame["modulo_comparison"];
    let excluded = comparison["terminal"].as_bool() == Some(true);
    if excluded {
        write!(out, "<section class='panel analysis-section'><h2>rust-tsume の無駄合比較</h2><p>参照手順の{}手目で終端。比較上の残り応手は0件、除外は{}件です。各合駒について、王手を続ける捕獲と、捕獲後の通常詰みまたは rust-tsume の再帰判定を確認しました。仕様正本の無駄合判定は Unknown です。</p></section>",
            label(&frame["ply"]), legal.len()).unwrap();
        write!(
            out,
            "<details><summary>全着手1手モデルの合法応手（{}件）と除外の根拠</summary>",
            legal.len()
        )
        .unwrap();
    } else if comparison.is_object() {
        let result = status(&comparison["terminal"], "詰み", "終端として成立せず");
        write!(out, "<p>rust-tsume の無駄合比較 {result}</p>").unwrap();
        if comparison["reason"].is_string() {
            write!(out, "<p>{}</p>", label(&comparison["reason"])).unwrap();
        }
    }
    write!(
        out,
        "<section class='panel analysis-section'><h2>全合法手（{}）</h2>",
        legal.len()
    )
    .unwrap();
    let value = score(&frame["value"]);
    let lower = score(&frame["value_lower"]);
    let upper = score(&frame["value_upper"]);
    let best = label(&frame["optimal_known"]);
    let pending = label(&frame["optimal_pending"]);
    write!(out, "<p>局面の評価 {value} ／ 証明境界 {lower} ～ {upper}</p><p>最善確定 {best} ／ 最善か未確定 {pending}</p>").unwrap();
    if legal.is_empty() {
        out.push_str("<p>合法手なし</p></section>");
        return;
    }
    out.push_str("<div class='analysis-table'><table><thead><tr><th scope='col'>着手</th><th scope='col'>L₀・判定</th><th scope='col'>手数の境界</th><th scope='col'>評価値・証明境界</th><th scope='col'>最善</th><th scope='col'>無駄合</th></tr></thead><tbody>");
    for m in legal {
        let (mate, best, value) = if m["L0"].as_bool() == Some(false) {
            ("対象外".into(), "対象外".into(), "対象外".into())
        } else {
            let value = format!(
                "{}<br>{} ～ {}",
                score(&m["value"]),
                score(&m["value_lower"]),
                score(&m["value_upper"])
            );
            (
                status(&m["mate"], "詰み証明済み", "不詰証明済み"),
                status(&m["optimal"], "最善確定", "最善から除外"),
                value,
            )
        };
        let usi = m["usi"].as_str().unwrap_or_default();
        let evidence = &comparison["excluded"][usi];
        let mu = if evidence.is_object() {
            let finish = status(
                &evidence["strict_mate"],
                "捕獲で詰み",
                "捕獲後も無駄合を再帰判定",
            );
            format!(
                "rust-tsume 比較で除外<br><code>{}</code> {finish}<br>仕様正本では Unknown",
                label(&evidence["capture"])
            )
        } else if m["interposition"].as_bool() == Some(true) {
            "Unknown<br>合駒候補（位置関係）".into()
        } else {
            "—".into()
        };
        write!(out, "<tr><th scope='row'>{}<br><code>{}</code></th><td>{}<br>{mate}</td><td>{} ～ {}</td><td>{value}</td><td>{best}</td><td>{mu}</td></tr>",
            label(&m["jp"]), label(&m["usi"]), label(&m["reason"]), label(&m["lower"]), label(&m["upper"])).unwrap();
    }
    out.push_str("</tbody></table></div><p>評価値は (手数, 持駒なしなら 1・駒余りなら 0)。着手行の境界はその着手を含みます。</p></section>");
    if excluded {
        out.push_str("</details>");
    }
}

pub fn page(path: &str) -> (u16, String) {
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    let name = parts.get(1).copied().unwrap_or(REPORTS[0]);
    let mut out = String::from("<div class='page-title'><h1>作品の探索・認証</h1></div>");
    report_tabs(&mut out, name);
    let line_name = parts.get(2).copied().unwrap_or("pv");
    let ply = parts.get(3).map_or(Ok(0), |part| part.parse::<usize>());
    if !REPORTS.contains(&name) || parts.len() > 4 || ply.is_err() {
        out.push_str("<p>作品または局面が見つかりません。</p>");
        return (404, shell(&out));
    }
    let file = Path::new("target/certificates").join(format!("{name}.json"));
    let report: Value = match fs::read(&file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(report) => report,
            Err(_) => {
                out.push_str("<p>認証結果の JSON を解釈できません。</p>");
                return (500, shell(&out));
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            out.push_str("<p>認証結果がありません。先にリポジトリのルートで <code>python3 -B engine/test_certificate.py</code> を実行してください。</p>");
            return (404, shell(&out));
        }
        Err(_) => {
            out.push_str("<p>認証結果の JSON を読み込めません。</p>");
            return (500, shell(&out));
        }
    };
    let mut lines: Vec<_> = [
        ("pv", "探索PV", &report["pv"]),
        ("reference", "参照手順", &report["reference"]),
        ("length_line", "最短手順の一例", &report["length_line"]),
    ]
    .into_iter()
    .filter(|(_, _, line)| line.is_object())
    .map(|(id, title, line)| (id.to_owned(), title.to_owned(), line))
    .collect();
    for (index, line) in items(&report["optimal_lines"]).iter().enumerate() {
        lines.push((
            format!("optimal-{}", index + 1),
            format!("本手順 {}", index + 1),
            line,
        ));
    }
    let Some((id, title, line)) = lines.iter().find(|(id, _, _)| id == line_name) else {
        out.push_str("<p>手順が見つかりません。</p>");
        return (404, shell(&out));
    };
    let ply = ply.unwrap();
    let frames = items(&line["frames"]);
    let Some(frame) = frames.get(ply) else {
        out.push_str("<p>局面が見つかりません。</p>");
        return (404, shell(&out));
    };
    let sfen = frame["sfen"].as_str().unwrap_or_default();
    let Ok(board) = Board::from_sfen(sfen) else {
        out.push_str("<p>認証結果の SFEN を解釈できません。</p>");
        return (500, shell(&out));
    };
    write!(
        out,
        "<nav class='analysis-links' aria-label='手順'><strong>{name}</strong>"
    )
    .unwrap();
    for (other_id, other_title, _) in &lines {
        let current = if id == other_id {
            " aria-current='page'"
        } else {
            ""
        };
        write!(
            out,
            "<a href='/analysis/{name}/{other_id}/0'{current}>{other_title}</a>"
        )
        .unwrap();
    }
    let url = format!("/analysis/{name}/{id}");
    let last = frames.len() - 1;
    let previous = ply
        .checked_sub(1)
        .and_then(|i| line["usi"][i].as_str())
        .unwrap_or_default();
    let turn = if board.turn == Color::Black {
        "☗ 先手番"
    } else {
        "☖ 後手番"
    };
    write!(out, "</nav><div class='workspace'><section class='panel position-panel'><div class='panel-heading'><h2>盤面</h2><span>{ply} / {last} 手　{turn}</span></div>").unwrap();
    board_html(&mut out, &board, previous);
    out.push_str("<nav class='analysis-links' aria-label='再生'>");
    for (destination, caption, enabled) in [
        (0, "初期局面", ply > 0),
        (ply.saturating_sub(1), "前の手", ply > 0),
        (ply + 1, "次の手", ply < last),
        (last, "最終局面", ply < last),
    ] {
        if enabled {
            write!(out, "<a href='{url}/{destination}'>{caption}</a>").unwrap();
        }
    }
    write!(out, "</nav><p class='analysis-sfen'>初期 SFEN<br><code>{}</code></p><p class='analysis-sfen'>現在の SFEN<br><code>{}</code></p></section><section class='panel'><h2>{title}</h2><ol class='move-list'>", label(&report["normalized_sfen"]), escape(sfen)).unwrap();
    for n in 0..frames.len() {
        let current = if n == ply { " aria-current='step'" } else { "" };
        let text = if n == 0 {
            "初期局面".into()
        } else {
            format!(
                "{}　{}　<code>{}</code>",
                n,
                label(&line["jp"][n - 1]),
                label(&line["usi"][n - 1])
            )
        };
        write!(
            out,
            "<li><a class='move' href='{url}/{n}'{current}>{text}</a></li>"
        )
        .unwrap();
    }
    out.push_str("</ol>");
    evidence(&mut out, &report);
    out.push_str("</section></div>");
    rows(&mut out, frame);
    (200, shell(&out))
}

fn evidence(out: &mut String, report: &Value) {
    let proof = &report["proof"];
    out.push_str("<h2>探索と認証</h2><dl class='analysis-evidence'>");
    let difference = &report["difference"];
    let difference_text = if difference.is_object() {
        format!(
            "{} 手目・探索 {} ／ 参照 {}<br><code>{}</code>",
            label(&difference["ply"]),
            label(&difference["pv"]),
            label(&difference["reference"]),
            label(&difference["sfen"])
        )
    } else if report["search"].as_str() == Some("MateFound") && report["reference"].is_object() {
        "一致".into()
    } else {
        UNKNOWN.into()
    };
    let stop = items(&report["stop"])
        .iter()
        .map(label)
        .collect::<Vec<_>>()
        .join("<br>");
    for (heading, text) in [
        ("探索状態", label(&report["search"])),
        ("候補の根拠", label(&report["candidate_reason"])),
        (
            "停止理由",
            if stop.is_empty() {
                UNKNOWN.into()
            } else {
                stop
            },
        ),
        (
            "探索ノード・実測時間",
            format!(
                "{} ノード ／ {} ms",
                label(&report["nodes"]),
                label(&report["wall_ms"])
            ),
        ),
        (
            "L₀ の手数境界（全着手を1手と数える）",
            format!(
                "{} ～ {}",
                label(&report["bounds"]["lower"]),
                label(&report["bounds"]["upper"])
            ),
        ),
        ("強制詰み", status(&proof["forced"], "証明済み", "否定済み")),
        ("不詰", status(&proof["no_mate"], "証明済み", "否定済み")),
        (
            "最短性",
            proof["shortest"]
                .as_u64()
                .map_or_else(|| label(&proof["shortest"]), |n| format!("{n} 手と認証")),
        ),
        ("評価値", score(&proof["value"])),
        ("最善手集合", label(&proof["optimal_moves"])),
        (
            "全本手順",
            status(&report["optimal_lines_complete"], "列挙完了", "列挙未完了"),
        ),
        ("参照手順との差", difference_text),
        ("無駄合考慮後の手数", label(&report["after_U"])),
        ("無駄合の判定根拠", label(&report["U"])),
        ("駒余り（L₀）", status(&proof["surplus"], "あり", "なし")),
        ("余詰", status(&proof["extra_solution"], "あり", "なし")),
        ("変同", status(&proof["equal_variation"], "あり", "なし")),
        ("作意", label(&proof["intended"])),
        (
            "作品の完全性",
            status(&proof["complete"], "確認済み", "不完全"),
        ),
    ] {
        write!(out, "<dt>{heading}</dt><dd>{text}</dd>").unwrap();
    }
    out.push_str("</dl>");
}
