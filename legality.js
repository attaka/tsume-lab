import { formatSfen } from './position.js';

const inventory = { P: 18, L: 4, N: 4, S: 4, G: 4, B: 2, R: 2, K: 2 };
const sideName = { b: '先手', w: '後手' };
const steps = {
  P: [[1, 0]],
  N: [[2, -1], [2, 1]],
  S: [[1, -1], [1, 0], [1, 1], [-1, -1], [-1, 1]],
  G: [[1, -1], [1, 0], [1, 1], [0, -1], [0, 1], [-1, 0]],
  K: [[1, -1], [1, 0], [1, 1], [0, -1], [0, 1], [-1, -1], [-1, 0], [-1, 1]],
};

function opponent(side) {
  return side === 'b' ? 'w' : 'b';
}

function square(token) {
  return [token.charCodeAt(1) - 97, 9 - Number(token[0])];
}

function rankFromFront(side, row) {
  return side === 'b' ? row : 8 - row;
}

function deadRank(piece, row) {
  if (piece.promoted) return false;
  const rank = rankFromFront(piece.side, row);
  return piece.type === 'N' ? rank < 2 : (piece.type === 'P' || piece.type === 'L') && rank === 0;
}

function clearPath(board, [row, col], [toRow, toCol]) {
  const dr = Math.sign(toRow - row);
  const dc = Math.sign(toCol - col);
  for (let r = row + dr, c = col + dc; r !== toRow || c !== toCol; r += dr, c += dc) {
    if (board[r][c]) return false;
  }
  return true;
}

function attacks(board, from, to) {
  const piece = board[from[0]][from[1]];
  const dr = to[0] - from[0];
  const dc = to[1] - from[1];
  if (dr === 0 && dc === 0) return false;

  const forward = dr * (piece.side === 'b' ? -1 : 1);
  const diagonal = Math.abs(dr) === Math.abs(dc);
  const orthogonal = dr === 0 || dc === 0;
  switch (piece.type) {
    case 'B':
      return (diagonal && clearPath(board, from, to))
        || (piece.promoted && orthogonal && Math.abs(dr + dc) === 1);
    case 'R':
      return (orthogonal && clearPath(board, from, to))
        || (piece.promoted && diagonal && Math.abs(dr) === 1);
    case 'L':
      if (!piece.promoted) return forward > 0 && dc === 0 && clearPath(board, from, to);
      break;
  }
  const type = piece.promoted ? 'G' : piece.type;
  return steps[type].some(([r, c]) => r === forward && c === dc);
}

function kingSquares(board, side) {
  const squares = [];
  for (const [r, rank] of board.entries()) {
    for (const [c, piece] of rank.entries()) {
      if (piece?.type === 'K' && piece.side === side) squares.push([r, c]);
    }
  }
  return squares;
}

function isAttacked(board, target, attacker) {
  return board.some((rank, r) => rank.some((piece, c) =>
    piece?.side === attacker && attacks(board, [r, c], target)));
}

function inCheck(board, side) {
  const [king] = kingSquares(board, side);
  return Boolean(king && isAttacked(board, king, opponent(side)));
}

function hasPawnOnFile(board, side, column) {
  return board.some(rank => {
    const piece = rank[column];
    return piece?.side === side && piece.type === 'P' && !piece.promoted;
  });
}

function validateInitial(position) {
  const { board, hands, turn } = position;
  const defender = opponent(turn);
  if (kingSquares(board, turn).length > 1 || kingSquares(board, defender).length !== 1) {
    return { status: 'unsupported', ply: 0, reason: '初期局面は双方に玉が1枚ずつあるか、手番側の玉だけを省略した配置にしてください。' };
  }

  const totals = { ...hands.b, K: 0 };
  for (const [type, count] of Object.entries(hands.w)) totals[type] += count;
  const pawnFiles = { b: new Set(), w: new Set() };
  for (const [r, rank] of board.entries()) {
    for (const [c, piece] of rank.entries()) {
      if (!piece) continue;
      totals[piece.type] += 1;
      if (deadRank(piece, r)) {
        return { status: 'invalid', ply: 0, reason: '初期局面に行き所のない駒があります。' };
      }
      if (piece.type === 'P' && !piece.promoted) {
        const files = pawnFiles[piece.side];
        if (files.has(c)) return { status: 'invalid', ply: 0, reason: '初期局面に二歩があります。' };
        files.add(c);
      }
    }
  }
  for (const [type, maximum] of Object.entries(inventory)) {
    if (totals[type] > maximum) {
      return { status: 'invalid', ply: 0, reason: `初期局面の駒 ${type} が盤上と持駒の合計で ${maximum} 枚を超えています。` };
    }
  }
  if (inCheck(board, defender)) {
    return { status: 'invalid', ply: 0, reason: '初期局面で手番ではない側の玉に王手がかかっています。' };
  }
  return null;
}

function evadesCheck(board, from, to, defender) {
  const moved = board[from[0]][from[1]];
  const target = board[to[0]][to[1]];
  if (target?.side === defender || target?.type === 'K' || !attacks(board, from, to)) return false;

  const reply = board.map(rank => rank.slice());
  reply[from[0]][from[1]] = null;
  // A mandatory promotion changes neither occupancy nor the attack on the defender's king.
  reply[to[0]][to[1]] = moved;
  return !inCheck(reply, defender);
}

function isPawnDropMate(position, pawnSquare) {
  const { board, turn: defender } = position;
  const [king] = kingSquares(board, defender);
  if (!king || !attacks(board, pawnSquare, king)) return false;

  // An adjacent pawn check cannot be interposed. Only a king move or capture of the pawn can evade it.
  for (const [r, rank] of board.entries()) {
    for (const [c, piece] of rank.entries()) {
      if (piece?.side !== defender) continue;
      const from = [r, c];
      if (piece.type !== 'K') {
        if (evadesCheck(board, from, pawnSquare, defender)) return false;
        continue;
      }
      for (const [dr, dc] of steps.K) {
        const to = [r + dr, c + dc];
        if (to.every(coord => coord >= 0 && coord < 9) && evadesCheck(board, from, to, defender)) {
          return false;
        }
      }
    }
  }
  return true;
}

function moveError(before, after, move) {
  const drop = move[1] === '*';
  const to = square(move.slice(2, 4));
  const moved = after.board[to[0]][to[1]];
  if (!drop) {
    const from = square(move.slice(0, 2));
    if (!attacks(before.board, from, to)) return '駒の動きに合わないか、途中に駒があります。';
  }
  if (deadRank(moved, to[0])) {
    return drop ? '行き所のない升に駒を打てません。' : '行き所のない升に移動する場合は成りが必要です。';
  }
  if (drop && moved.type === 'P' && hasPawnOnFile(before.board, moved.side, to[1])) {
    return '同じ筋に自分の成っていない歩があるため、二歩です。';
  }
  if (inCheck(after.board, before.turn)) return '着手後に自玉に王手がかかっています。';
  if (drop && moved.type === 'P' && isPawnDropMate(after, to)) return '打ち歩詰めです。';
  return '';
}

function positionKey(position) {
  const sfen = formatSfen(position);
  return sfen.slice(0, sfen.lastIndexOf(' '));
}

export function validateReplay({ moves, positions }) {
  const initialError = validateInitial(positions[0]);
  if (initialError) return initialError;

  const nonChecks = { b: 0, w: 0 };
  const occurrences = new Map([[positionKey(positions[0]), [{ ...nonChecks }]]]);
  let repetitionPly;
  for (const [index, move] of moves.entries()) {
    const before = positions[index];
    const after = positions[index + 1];
    const ply = index + 1;
    const reason = moveError(before, after, move);
    if (reason) return { status: 'invalid', ply, reason };

    if (!inCheck(after.board, after.turn)) nonChecks[before.turn] += 1;
    const key = positionKey(after);
    const previous = occurrences.get(key) ?? [];
    if (previous.length === 3) {
      const first = previous.shift();
      const checkingSides = ['b', 'w'].filter(side => first[side] === nonChecks[side]);
      if (checkingSides.length === 2) {
        return { status: 'unsupported', ply, reason: '双方が連続で王手をかける反復の扱いは未判定です。' };
      }
      if (checkingSides.length === 1) {
        return { status: 'invalid', kind: 'perpetual-check', ply, reason: `${sideName[checkingSides[0]]}の連続王手の千日手が成立しました。` };
      }
      repetitionPly ??= ply;
    }
    previous.push({ ...nonChecks });
    occurrences.set(key, previous);
  }
  return { status: 'valid', ply: moves.length, reason: '', repetitionPly };
}
