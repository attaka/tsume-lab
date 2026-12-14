import { formatSfen, replay, ReplayError } from './position.js'
import { makeFeedback, restoreFeedback } from './feedback.js'
import { validateReplay } from './legality.js'

const sample = {
  sfen: '4k4/9/1p3s3/5P3/9/9/9/9/4K4 b - 1',
  usi: '4d4c+ 8c8d S*3c 5a4a',
}
const names = { P: '歩', L: '香', N: '桂', S: '銀', G: '金', B: '角', R: '飛', K: '玉' }
const promotedNames = { P: 'と', L: '杏', N: '圭', S: '全', B: '馬', R: '龍' }
const sideNames = { b: '先手', w: '後手' }
const ranks = 'abcdefghi'
const handTypes = 'RBGSNLP'

const byId = id => document.getElementById(id)
const board = byId('board')
const initialSfen = byId('initial-sfen')
const usi = byId('usi')
const loadError = byId('load-error')
const validationStatus = byId('validation-status')
const validationJump = byId('validation-jump')
const moves = byId('moves')
const currentSfen = byId('current-sfen')
const copyStatus = byId('copy-status')
const note = byId('feedback-note')
const feedbackStatus = byId('feedback-status')
const restoreStatus = byId('restore-status')

let track
let ply
let moveButtons = []

function element(tag, className, content) {
  const node = document.createElement(tag)
  node.className = className
  if (content !== undefined) node.textContent = content
  return node
}

const filesRow = element('div', 'board-row files')
filesRow.setAttribute('role', 'row')
for (let file = 9; file >= 1; file--) {
  const header = element('span', 'coordinate', file)
  header.setAttribute('role', 'columnheader')
  filesRow.append(header)
}
board.append(filesRow)

const squares = Array.from(ranks, rank => {
  const row = element('div', 'board-row')
  row.setAttribute('role', 'row')
  const cells = Array.from({ length: 9 }, (_, column) => {
    const cell = element('div', 'square')
    cell.setAttribute('role', 'cell')
    cell.dataset.square = `${9 - column}${rank}`
    row.append(cell)
    return cell
  })
  const label = element('span', 'coordinate rank', rank)
  label.setAttribute('role', 'rowheader')
  row.append(label)
  board.append(row)
  return cells
})

function showHand(container, hand) {
  const chips = []
  for (const type of handTypes) {
    if (hand[type] === 0) continue
    chips.push(element('li', 'hand-piece', `${names[type]} × ${hand[type]}`))
  }
  container.replaceChildren(...(chips.length ? chips : [element('li', 'hand-empty', 'なし')]))
}

function showPly(index) {
  ply = index
  const position = track.positions[ply]
  const token = track.moves[ply - 1]
  let from
  let to
  if (token) {
    from = token.slice(0, 2)
    to = token.slice(2, 4)
  }

  for (const [row, cells] of squares.entries()) {
    for (const [column, cell] of cells.entries()) {
      const address = cell.dataset.square
      const piece = position.board[row][column]
      cell.classList.toggle('from', address === from)
      cell.classList.toggle('to', address === to)
      cell.replaceChildren()
      if (piece) {
        const name = piece.promoted ? promotedNames[piece.type] : names[piece.type]
        const tile = element('span', `piece ${piece.side}${piece.promoted ? ' promoted' : ''}`, name)
        tile.setAttribute('aria-hidden', 'true')
        cell.append(tile)
        cell.setAttribute('aria-label', `${address} ${sideNames[piece.side]}の${name}`)
      } else {
        cell.setAttribute('aria-label', `${address} 空き`)
      }
    }
  }

  showHand(byId('white-hand'), position.hands.w)
  showHand(byId('black-hand'), position.hands.b)
  byId('ply-status').textContent = `${ply} / ${track.moves.length} 手`
  byId('turn-status').textContent = `${position.turn === 'b' ? '☗' : '☖'} ${sideNames[position.turn]}の手番`
  currentSfen.value = formatSfen(position)
  copyStatus.textContent = ''
  byId('first').disabled = byId('previous').disabled = ply === 0
  byId('next').disabled = byId('last').disabled = ply === track.moves.length

  for (const [moveIndex, button] of moveButtons.entries()) {
    if (moveIndex === ply) button.setAttribute('aria-current', 'step')
    else button.removeAttribute('aria-current')
  }
  const active = moveButtons[ply]
  const listBounds = moves.getBoundingClientRect()
  const activeBounds = active.getBoundingClientRect()
  if (activeBounds.top < listBounds.top) moves.scrollTop += activeBounds.top - listBounds.top
  if (activeBounds.bottom > listBounds.bottom) moves.scrollTop += activeBounds.bottom - listBounds.bottom
}

function validationMessage({ status, kind, ply, reason, repetitionPly }, moveTokens) {
  if (status === 'valid') {
    const summary = ply ? `入力された ${ply} 手の合法性を確認しました。` : '初期局面の配置を確認しました。'
    const repetition = repetitionPly ? `${repetitionPly} 手目で同一局面が 4 回現れました。` : ''
    return summary + repetition
  }
  const location = ply ? `${ply} 手目「${moveTokens[ply - 1]}」` : '初期局面'
  if (kind === 'perpetual-check') return `${location}で${reason}`
  const summary = status === 'unsupported' ? 'は検証対象外です。' : 'に問題があります。'
  return location + summary + reason
}

function showValidation(validation) {
  const { status, ply } = validation
  validationStatus.dataset.result = status
  validationJump.hidden = status !== 'invalid' || ply === 0
  validationJump.onclick = validationJump.hidden ? null : () => {
    showPly(ply)
    moveButtons[ply].focus({ preventScroll: true })
  }
  validationStatus.textContent = validationMessage(validation, track.moves)
}

function showTrack(nextTrack, index = 0) {
  const validation = validateReplay(nextTrack)
  track = nextTrack
  loadError.textContent = ''
  moveButtons = ['初期局面', ...track.moves].map((label, moveIndex) => {
    const button = element('button', 'move')
    button.type = 'button'
    button.append(element('span', 'move-number mono', moveIndex), element('span', moveIndex ? 'mono' : '', label))
    button.addEventListener('click', () => showPly(moveIndex))
    return button
  })
  const rows = moveButtons.map(button => {
    const row = element('li', 'move-row')
    row.append(button)
    return row
  })
  moves.replaceChildren(...rows)
  moves.scrollTop = 0
  showPly(index)
  showValidation(validation)
}

function loadSample() {
  initialSfen.value = sample.sfen
  usi.value = sample.usi
  showTrack(replay(sample.sfen, sample.usi))
}

byId('sample').addEventListener('click', loadSample)
byId('load-form').addEventListener('submit', event => {
  event.preventDefault()
  try {
    showTrack(replay(initialSfen.value, usi.value))
  } catch (error) {
    let earlierIssue = ''
    if (error instanceof ReplayError) {
      const validation = validateReplay(error.prefix)
      if (validation.status === 'invalid') {
        earlierIssue = `入力の${validationMessage(validation, error.prefix.moves)} `
      }
    }
    loadError.textContent = `${earlierIssue}${error.message} 表示中の局面は引き続き操作できます。`
  }
})

byId('first').addEventListener('click', () => showPly(0))
byId('previous').addEventListener('click', () => showPly(ply - 1))
byId('next').addEventListener('click', () => showPly(ply + 1))
byId('last').addEventListener('click', () => showPly(track.moves.length))

byId('copy-sfen').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(currentSfen.value)
    copyStatus.textContent = '現在の SFEN をコピーしました。'
  } catch {
    currentSfen.select()
    copyStatus.textContent = '現在の SFEN を選択しました。コピーのショートカットを使ってください。'
  }
})

byId('feedback-form').addEventListener('submit', async event => {
  event.preventDefault()
  const description = note.value.trim()
  if (!description) {
    feedbackStatus.textContent = '指摘内容を入力してください。'
    note.focus()
    return
  }

  const selectedTrack = track
  const selectedPly = ply
  try {
    const response = await fetch('/package.json')
    if (!response.ok) throw new Error('アプリのバージョンを取得できませんでした。')
    const { version } = await response.json()
    const data = makeFeedback(selectedTrack, selectedPly, description, version)
    const blob = new Blob([JSON.stringify(data, null, 2) + '\n'], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const link = element('a', '')
    link.href = url
    link.download = `tsume-lab-feedback-${selectedPly}.json`
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
    feedbackStatus.textContent = `${selectedPly} 手目の JSON の保存を開始しました。`
  } catch (error) {
    feedbackStatus.textContent = error.message
  }
})

byId('restore-form').addEventListener('submit', async event => {
  event.preventDefault()
  const file = byId('feedback-file').files[0]
  try {
    let data
    try {
      data = JSON.parse(await file.text())
    } catch {
      throw new Error('JSON を読み取れませんでした。保存した局面フィードバックを選んでください。')
    }
    const restored = restoreFeedback(data)
    showTrack(restored.track, restored.ply)
    initialSfen.value = formatSfen(restored.track.positions[0])
    usi.value = restored.track.moves.join(' ')
    note.value = restored.note
    restoreStatus.textContent = `${restored.ply} 手目の局面を復元しました。`
  } catch (error) {
    restoreStatus.textContent = error.message
  }
})

loadSample()
