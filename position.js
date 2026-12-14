const HAND_TYPES = 'RBGSNLP';
const PROMOTABLE_TYPES = 'RBPSNL';

export function parseSfen(sfen) {
  const fields = sfen.trim().split(/\s+/u);
  if (fields.length !== 4) {
    throw new Error('SFEN は盤面・手番・持駒・手数の4項目を空白で区切って入力してください。');
  }

  const [boardField, turn, handsField, moveField] = fields;
  const ranks = boardField.split('/');
  if (ranks.length !== 9) {
    throw new Error('SFEN の盤面は「/」で区切った9段で指定してください。');
  }
  if (turn !== 'b' && turn !== 'w') {
    throw new Error('SFEN の手番は先手 b または後手 w で指定してください。');
  }

  const moveNumber = Number(moveField);
  if (!/^[1-9][0-9]*$/u.test(moveField) || !Number.isSafeInteger(moveNumber)) {
    throw new Error('SFEN の手数は有効な正の整数で指定してください。');
  }

  return {
    board: ranks.map(parseRank),
    hands: parseHands(handsField),
    turn,
    moveNumber,
  };
}

function parseRank(rank, index) {
  if (!/^(?:[1-9]|\+?[RBGSNLPKrbgsnlpk])+$/u.test(rank) || /[1-9]{2}/u.test(rank)) {
    throw new Error(`SFEN の盤面 ${index + 1} 段目に無効な駒または空き升の表記があります。`);
  }

  const squares = [];
  for (const token of rank.match(/\+?[RBGSNLPKrbgsnlpk]|[1-9]/gu)) {
    if (/^[1-9]$/u.test(token)) {
      squares.push(...Array(Number(token)).fill(null));
      continue;
    }

    const promoted = token.startsWith('+');
    const letter = token.at(-1);
    const type = letter.toUpperCase();
    if (promoted && !PROMOTABLE_TYPES.includes(type)) {
      throw new Error(`SFEN の盤面 ${index + 1} 段目の ${token} は成駒にできません。`);
    }
    squares.push({ side: letter === type ? 'b' : 'w', type, promoted });
  }

  if (squares.length !== 9) {
    throw new Error(`SFEN の盤面 ${index + 1} 段目は9升で指定してください（入力は ${squares.length} 升）。`);
  }
  return squares;
}

function parseHands(field) {
  const emptyHand = () => Object.fromEntries([...HAND_TYPES].map((type) => [type, 0]));
  const hands = { b: emptyHand(), w: emptyHand() };
  if (field === '-') {
    return hands;
  }
  if (!/^(?:[1-9][0-9]*[RBGSNLPrbgsnlp]|[RBGSNLPrbgsnlp])+$/u.test(field)) {
    throw new Error('SFEN の持駒は駒の英字と枚数で指定してください。持駒なしは「-」です。');
  }

  for (const [, digits, letter] of field.matchAll(/([0-9]*)([RBGSNLPrbgsnlp])/gu)) {
    const count = digits ? Number(digits) : 1;
    if (!Number.isSafeInteger(count) || digits === '1') {
      throw new Error(`SFEN の持駒 ${digits}${letter} の枚数が無効です。1枚のときは数字を省略してください。`);
    }
    const type = letter.toUpperCase();
    const hand = hands[letter === type ? 'b' : 'w'];
    if (hand[type]) {
      throw new Error(`SFEN の持駒 ${letter} が重複しています。枚数をまとめて入力してください。`);
    }
    hand[type] = count;
  }
  return hands;
}

export function formatSfen({ board, hands, turn, moveNumber }) {
  const ranks = board.map((rank) => rank.map((piece) => {
    if (piece === null) {
      return '.';
    }
    const letter = piece.side === 'b' ? piece.type : piece.type.toLowerCase();
    return piece.promoted ? `+${letter}` : letter;
  }).join('').replace(/\.+/gu, (empty) => String(empty.length)));

  let handField = '';
  for (const side of ['b', 'w']) {
    for (const type of HAND_TYPES) {
      const count = hands[side][type];
      if (count) {
        const letter = side === 'b' ? type : type.toLowerCase();
        handField += count === 1 ? letter : `${count}${letter}`;
      }
    }
  }
  return `${ranks.join('/')} ${turn} ${handField || '-'} ${moveNumber}`;
}

function square(file, rank) {
  return [rank.charCodeAt(0) - 'a'.charCodeAt(0), 9 - Number(file)];
}

function canPromote(piece, fromRow, toRow) {
  if (piece.promoted || !PROMOTABLE_TYPES.includes(piece.type)) {
    return false;
  }
  return piece.side === 'b' ? Math.min(fromRow, toRow) <= 2 : Math.max(fromRow, toRow) >= 6;
}

export function applyMove(position, usi) {
  const drop = /^([RBGSNLP])\*([1-9])([a-i])$/u.exec(usi);
  const move = /^([1-9])([a-i])([1-9])([a-i])(\+)?$/u.exec(usi);
  if (!drop && !move) {
    throw new Error('USI 着手は 7g7f、2b3c+、P*5e などの形式で入力してください。');
  }
  if (position.moveNumber === Number.MAX_SAFE_INTEGER) {
    throw new Error('着手後の SFEN の手数が扱える上限を超えます。');
  }

  const { turn } = position;
  const board = position.board.map((rank) => rank.slice());
  const hands = { b: { ...position.hands.b }, w: { ...position.hands.w } };
  const hand = hands[turn];

  if (drop) {
    const [, type, file, rank] = drop;
    const [row, column] = square(file, rank);
    if (board[row][column]) {
      throw new Error('駒がある升には打てません。');
    }
    if (!hand[type]) {
      throw new Error(`手番側の持駒に ${type} がありません。`);
    }
    board[row][column] = { side: turn, type, promoted: false };
    hand[type] -= 1;
  } else {
    const [, fromFile, fromRank, toFile, toRank, promotion] = move;
    const [fromRow, fromColumn] = square(fromFile, fromRank);
    const [toRow, toColumn] = square(toFile, toRank);
    const piece = board[fromRow][fromColumn];
    const target = board[toRow][toColumn];
    if (!piece || piece.side !== turn) {
      throw new Error('移動元に手番側の駒がありません。');
    }
    if (target?.side === turn) {
      throw new Error('移動先に自分の駒があります。');
    }
    if (target?.type === 'K') {
      throw new Error('玉を取る着手は再生できません。');
    }
    if (promotion && !canPromote(piece, fromRow, toRow)) {
      throw new Error('成りを指定できない駒または移動です。');
    }

    if (target) {
      if (hand[target.type] === Number.MAX_SAFE_INTEGER) {
        throw new Error('駒取り後の持駒の枚数が扱える上限を超えます。');
      }
      hand[target.type] += 1;
    }
    board[fromRow][fromColumn] = null;
    board[toRow][toColumn] = { ...piece, promoted: piece.promoted || Boolean(promotion) };
  }

  return { board, hands, turn: turn === 'b' ? 'w' : 'b', moveNumber: position.moveNumber + 1 };
}

export class ReplayError extends Error {
  constructor(message, prefix, cause) {
    super(message, { cause });
    this.prefix = prefix;
  }
}

export function replay(sfen, usiText) {
  const initial = parseSfen(sfen);
  const input = usiText.trim();
  const moves = input ? input.split(/\s+/u) : [];
  const positions = [initial];

  for (const [index, usi] of moves.entries()) {
    try {
      positions.push(applyMove(positions[index], usi));
    } catch (error) {
      const prefix = { moves: moves.slice(0, index), positions };
      throw new ReplayError(`入力の ${index + 1} 手目「${usi}」を再生できません。${error.message}`, prefix, error);
    }
  }

  return { moves, positions };
}
