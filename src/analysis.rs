use rust_tsume::{
    board::Board,
    piece::{Color, HandKind, PieceKind},
};
use serde_json::Value;
use std::{fmt::Write, fs, path::Path};
use tsume_lab::native::{analyze, Limits};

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

fn native_status(value: &str) -> String {
    match value {
        "proved" => "証明済み",
        "unknown" => "Unknown（未確定）",
        "forced_mate" => "強制詰み",
        "dfpn_win" => "詰み",
        "dfpn_lose" => "不詰み",
        "dfpn_unknown" => "Unknown（未確定）",
        "mate" => "詰み探索成功",
        "no_mate" => "不詰み探索完了",
        "proof_dag_unavailable" => "証明用の探索履歴を取得できません",
        "disproof_certificate_unavailable" => "不詰み証明書がありません",
        "rt_unknown_without_stop_detail" => "検査履歴なし（停止理由の詳細なし）",
        other => other,
    }
    .to_owned()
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

fn defense_branch(pv: &[String], ply: usize, reply: &str) -> Vec<String> {
    let mut branch = pv
        .iter()
        .take(ply.saturating_sub(1))
        .cloned()
        .collect::<Vec<_>>();
    branch.push(reply.to_owned());
    branch
}

pub fn native_page(sfen: Option<&str>) -> (u16, String) {
    let mut out = String::from("<main><section class='panel'><h1>詰み探索の確認</h1><p>入力した SFEN を native 探索し、探索 PV と検査済み上界の代表線を別々に表示します。</p><form method='post' action='/native' enctype='application/x-www-form-urlencoded'><label for='sfen'>SFEN</label><textarea id='sfen' name='sfen' rows='2' class='mono' required>");
    if let Some(sfen) = sfen {
        out.push_str(&escape(sfen));
    }
    out.push_str(
        "</textarea><button class='primary' type='submit'>解析する</button></form></section>",
    );
    let Some(sfen) = sfen else {
        out.push_str("</main>");
        return (200, shell(&out));
    };
    match analyze(sfen, false, Limits::default()) {
        Err(error) => {
            write!(
                out,
                "<p class='message' role='alert'>{}</p>",
                escape(&error)
            )
            .unwrap();
        }
        Ok(report) => {
            let reason = report
                .stop_reason
                .as_deref()
                .map(native_status)
                .unwrap_or_else(|| "該当なし".into());
            write!(out, "<section class='panel analysis-section'><h2>解析結果</h2><p>探索状態: {} ／ 強制詰み: {} ／ 最短性: {} ／ 作意判定: {}</p><p>Unknown の理由: {}</p><p>探索訪問数: {} ／ 検証ノード数: {}</p><p>実測時間: 探索 {:.2} ms ／ 検証 {:.2} ms</p><p>持駒モード: 明示指定（補完なし） ／ 評価モデル: 全着手1手・初期履歴のみ</p><p>制限: 検索 {} ms・{}訪問、検証 {}ノード、TT {} MB</p></section>", escape(&native_status(report.search_status)), escape(&native_status(report.forced_mate)), escape(&native_status(report.shortest)), escape(&native_status(report.work_judgment)), escape(&reason), report.search_visits, report.proof.as_ref().map_or_else(|| "不明（未完了または未実施）".to_owned(), |p| p.verifier_nodes.to_string()), report.search_us as f64 / 1000.0, report.verification_us as f64 / 1000.0, report.limits.stage_ms, report.limits.search_visits, report.limits.verification_nodes, report.limits.tt_mb).unwrap();
            render_line(
                &mut out,
                "探索 PV",
                "search",
                &report.root_sfen,
                &report.search_pv,
            );
            if let Some(proof) = report.proof {
                render_line(
                    &mut out,
                    &format!("検査済み上界 {} 手の代表線", proof.upper_bound),
                    "proof",
                    &report.root_sfen,
                    &proof.pv,
                );
                for (branch_index, defense) in proof.defenses.into_iter().enumerate() {
                    let branch = defense_branch(&proof.pv, defense.ply, &defense.reply);
                    write!(
                        out,
                        "<p>変化: {}手目の応手 {}（応手後の上界 {} 手）</p>",
                        defense.ply,
                        escape(&defense.reply),
                        defense.remaining_upper_bound
                    )
                    .unwrap();
                    render_line(
                        &mut out,
                        "検査済み上界の応手変化",
                        &format!("branch-{}", branch_index + 1),
                        &report.root_sfen,
                        &branch,
                    );
                }
            }
        }
    }
    out.push_str("</main>");
    (200, shell(&out))
}

fn render_line(out: &mut String, title: &str, id_prefix: &str, sfen: &str, line: &[String]) {
    write!(
        out,
        "<section class='panel analysis-section'><h2>{}</h2>",
        escape(title)
    )
    .unwrap();
    let Ok(mut board) = Board::from_sfen(sfen) else {
        out.push_str("<p>盤面を復元できません。</p></section>");
        return;
    };
    let mut legal_line = Vec::new();
    let mut invalid_move = None;
    for token in line {
        let Some(mv) = rust_tsume::board::Move::from_usi(token) else {
            invalid_move = Some(format!("USI形式が不正: {token}"));
            break;
        };
        if !rust_tsume::movegen::legal_moves(&board).contains(&mv) {
            invalid_move = Some(format!("合法手ではないため再生を中止: {token}"));
            break;
        }
        board = board.apply(mv);
        legal_line.push((token, board.clone()));
    }
    let Ok(mut board) = Board::from_sfen(sfen) else {
        unreachable!();
    };
    if !line.is_empty() {
        out.push_str("<nav class='analysis-links' aria-label='手順の各局面'>");
        write!(out, "<a href='#{id_prefix}-ply-0'>初期局面</a>").unwrap();
        for i in 0..legal_line.len() {
            write!(
                out,
                "<a href='#{id_prefix}-ply-{}'>{}手目</a>",
                i + 1,
                i + 1
            )
            .unwrap();
        }
        out.push_str("</nav>");
    }
    write!(out, "<div id='{id_prefix}-ply-0'>").unwrap();
    board_html(out, &board, "");
    out.push_str("</div>");
    for (i, (token, next_board)) in legal_line.iter().enumerate() {
        board = next_board.clone();
        write!(
            out,
            "<div id='{id_prefix}-ply-{}'><h3>{}手目: {}</h3>",
            i + 1,
            i + 1,
            escape(token)
        )
        .unwrap();
        board_html(out, &board, token);
        out.push_str("</div>");
    }
    if let Some(reason) = invalid_move {
        write!(
            out,
            "<p class='message' role='alert'>{}</p>",
            escape(&reason)
        )
        .unwrap();
    }
    if line.is_empty() {
        out.push_str("<p>表示できる手順はありません。</p>");
    }
    out.push_str("</section>");
}

#[cfg(test)]
mod native_page_tests {
    use super::{defense_branch, native_page, render_line, Board, Color};

    #[test]
    fn native_form_renders_without_running_search() {
        let (status, html) = native_page(None);
        assert_eq!(status, 200);
        assert!(html.contains("action='/native'"));
        assert!(html.contains("name='sfen'"));
    }

    #[test]
    fn toybox_defense_branch_replays_from_the_1_based_reply_ply() {
        let pv = vec!["9f5b".to_owned(), "6a5b".to_owned(), "S*6b".to_owned()];
        assert_eq!(defense_branch(&pv, 2, "4a5b"), ["9f5b", "4a5b"]);
        let mut board = Board::from_sfen("3sks3/9/4+P4/9/9/+B8/9/9/9 b S2rb4gs4n4l17p 1").unwrap();
        for mv in defense_branch(&pv, 2, "4a5b") {
            board = board.apply(rust_tsume::board::Move::from_usi(&mv).unwrap());
        }
        assert_eq!(board.turn, Color::Black);
        let full_pv_end = Board::from_sfen("3sks3/9/4+P4/9/9/+B8/9/9/9 b S2rb4gs4n4l17p 1")
            .unwrap()
            .apply(rust_tsume::board::Move::from_usi("9f5b").unwrap())
            .apply(rust_tsume::board::Move::from_usi("6a5b").unwrap())
            .apply(rust_tsume::board::Move::from_usi("S*6b").unwrap());
        assert_ne!(board.to_sfen(), full_pv_end.to_sfen());
    }

    #[test]
    fn replay_section_ids_are_unique_between_pv_and_proof() {
        let mut html = String::new();
        let line = ["5i5h".to_owned()];
        let sfen = "4k4/9/9/9/9/9/9/9/4K4 b - 1";
        render_line(&mut html, "PV", "search", sfen, &line);
        render_line(&mut html, "proof", "proof", sfen, &line);
        render_line(&mut html, "枝1", "branch-1", sfen, &line);
        render_line(&mut html, "枝2", "branch-2", sfen, &line);
        assert!(html.contains("id='search-ply-1'"));
        assert!(html.contains("id='proof-ply-1'"));
        assert_eq!(html.matches("id='search-ply-1'").count(), 1);
        assert_eq!(html.matches("id='proof-ply-1'").count(), 1);
        assert!(html.contains("id='branch-1-ply-1'"));
        assert!(html.contains("id='branch-2-ply-1'"));
        assert_eq!(html.matches("id='branch-1-ply-1'").count(), 1);
        assert_eq!(html.matches("id='branch-2-ply-1'").count(), 1);
    }

    #[test]
    fn invalid_sfen_is_reported_in_japanese() {
        let (status, html) = native_page(Some("bad sfen"));
        assert_eq!(status, 200);
        assert!(html.contains("SFEN"));
        assert!(html.contains("role='alert'"));
    }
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
