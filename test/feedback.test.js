import assert from 'node:assert/strict'
import test from 'node:test'
import { makeFeedback, restoreFeedback } from '../feedback.js'
import { replay } from '../position.js'

const initialSfen = '4k4/9/1p3s3/5P3/9/9/9/9/4K4 b - 18'
const moves = ['4d4c+', '8c8d', 'S*3c', '5a4a']
const track = replay(initialSfen, moves.join(' '))

test('feedback restores an intermediate position, full move list and note', () => {
  const feedback = makeFeedback(track, 3, '銀を打った局面', '0.1.0')
  assert.deepEqual(feedback, {
    appVersion: '0.1.0',
    initialSfen,
    currentSfen: '4k4/9/5+PS2/1p7/9/9/9/9/4K4 w - 21',
    moves,
    ply: 3,
    note: '銀を打った局面',
  })
  assert.deepEqual(restoreFeedback(JSON.parse(JSON.stringify(feedback))), {
    track, ply: 3, note: '銀を打った局面',
  })
})

test('feedback rejects a mismatched position or invalid replay payload', () => {
  const feedback = makeFeedback(track, 1, '', '0.1.0')
  assert.throws(() => restoreFeedback({ ...feedback, currentSfen: initialSfen }), /一致しません/)
  assert.throws(() => restoreFeedback({ ...feedback, ply: 5 }), /JSON 形式/)
  assert.throws(() => restoreFeedback({ ...feedback, moves: ['8c8d'] }), /1 手目/)
})
