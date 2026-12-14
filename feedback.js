import { formatSfen, replay } from './position.js'

export function makeFeedback(track, ply, note, appVersion) {
  return {
    appVersion,
    initialSfen: formatSfen(track.positions[0]),
    currentSfen: formatSfen(track.positions[ply]),
    moves: track.moves,
    ply,
    note,
  }
}

export function restoreFeedback(data) {
  if (!data || typeof data !== 'object'
    || typeof data.initialSfen !== 'string' || typeof data.currentSfen !== 'string'
    || !Array.isArray(data.moves) || !data.moves.every(move => typeof move === 'string' && /^\S+$/.test(move))
    || !Number.isSafeInteger(data.ply) || data.ply < 0 || data.ply > data.moves.length
    || typeof data.note !== 'string' || typeof data.appVersion !== 'string') {
    throw new Error('局面フィードバックの JSON 形式を確認してください。')
  }

  const track = replay(data.initialSfen, data.moves.join(' '))
  if (formatSfen(track.positions[data.ply]) !== data.currentSfen) {
    throw new Error('再生した局面と JSON の現在 SFEN が一致しません。')
  }
  return { track, ply: data.ply, note: data.note }
}
