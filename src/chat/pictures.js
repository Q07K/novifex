// Pictures in a message. The engine keeps the files. A message, a draft and a waiting message only have their names,
// so a picture is a piece { kind: "picture", title, name, width, height }.
import { ask } from '../engine.js'
import { contentOf } from '../files/content.js'
import { piece } from '../pieces.js'
import { words } from '../words.js'

export const t = words({
  en: {
    add: 'Add a picture',
    attach: 'Attach',
    picture: 'Picture',
    count: 'Pictures: {count}',
    large: 'Show large: {name}',
    remove: 'Take off: {name}',
    close: 'Close',
    gone: 'The picture is no longer there.',
    unreadable: '{name} could not be read as a picture.',
    most: 'A message can have at most {count} pictures.',
    wordsToo: 'Write a few words too, so that the model knows what to do with the picture.',
    blind: 'This model cannot see pictures. It only gets your words.',
    without: 'Go on without pictures',
    withoutAbout: 'Then no model in this chat gets the pictures so far any more, not even one that can see them.',
  },
  ko: {
    add: '그림 넣기',
    attach: '첨부',
    picture: '그림',
    count: '그림 {count}개',
    large: '크게 보기: {name}',
    remove: '빼기: {name}',
    close: '닫기',
    gone: '그림이 더는 없습니다.',
    unreadable: '{name}을(를) 그림으로 읽지 못했습니다.',
    most: '메시지 하나에 그림을 {count}개까지 넣을 수 있습니다.',
    wordsToo: '그림으로 무엇을 할지 모델이 알 수 있게 글도 조금 적어 주세요.',
    blind: '이 모델은 그림을 보지 못합니다. 글만 전달됩니다.',
    without: '그림 없이 계속하기',
    withoutAbout: '그림 없이 계속하면, 그림을 볼 수 있는 모델로 바꿔도 이 채팅에서는 지금까지의 그림이 전달되지 않습니다.',
  },
})

/** Pixels of the longer side. Models make larger pictures smaller themselves. */
const LONGEST = 1600
/** The same for what the model looks at itself, a page or a file: enough to read a page. */
export const SHARP = 1280
/** A PNG larger than this is a photo or something like it, which is much smaller as a JPEG. */
const LARGE = 1_500_000
/** The same number as in the engine. */
export const MOST = 8
/** What a browser can open and a person may have. All of it becomes PNG or JPEG, because not every server reads more. */
export const KINDS = ['image/png', 'image/jpeg', 'image/webp', 'image/gif']

export const isPicture = (item) => item.kind === 'picture'
/** For an order: the names of the pictures among these pieces. */
export const namesOf = (pieces) => pieces.filter(isPicture).map(({ name }) => name)
/** The pictures of a message that was sent, as pieces. The same picture can be there twice. */
export const piecesOf = (pictures = []) => pictures.map((picture) => ({ ...piece({ kind: 'picture', title: t('picture') }), ...picture }))

/** Width and height that fit, with the same shape. */
export function smaller(width, height, longest = LONGEST) {
  const part = Math.min(1, longest / Math.max(width, height))
  return [width, height].map((side) => Math.max(1, Math.round(side * part)))
}

/** A picture of the folder as a file, or null if it is none. A model gets it with the message and does not have to read it first. */
export async function pictureFile(folder, path) {
  if (!/\.(png|jpe?g|webp|gif)$/i.test(path)) return null
  const { picture } = (await contentOf(folder, path)).what
  if (!KINDS.includes(picture?.kind)) return null
  return new File([Uint8Array.from(atob(picture.base64), (sign) => sign.charCodeAt(0))], path.split('/').at(-1), { type: picture.kind })
}

/** Gives a file to the engine and returns the piece for the message. */
export async function pictureFrom(file, longest = LONGEST) {
  const title = file.name || t('picture')
  const bitmap = await createImageBitmap(file).catch(() => null)
  if (!bitmap) throw Error(t('unreadable', { name: title }))
  const [width, height] = smaller(bitmap.width, bitmap.height, longest)
  // Drawing it anew also leaves out what a camera writes into its files, such as the place.
  const canvas = Object.assign(document.createElement('canvas'), { width, height })
  const pen = canvas.getContext('2d')
  pen.fillStyle = 'white'
  pen.fillRect(0, 0, width, height)
  pen.imageSmoothingQuality = 'high'
  pen.drawImage(bitmap, 0, 0, width, height)
  bitmap.close()
  const save = (type) => new Promise((done) => canvas.toBlob(done, type, 0.9))
  let blob = await save(file.type === 'image/jpeg' ? file.type : 'image/png')
  if (blob.size > LARGE) blob = await save('image/jpeg')
  const url = await new Promise((done) => {
    const reader = new FileReader()
    reader.onload = () => done(reader.result)
    reader.readAsDataURL(blob)
  })
  const kept = await ask('chat', 'add_picture', { base64: url.slice(url.indexOf(',') + 1) })
  return { ...piece({ kind: 'picture', title }), ...kept }
}

/** The server and the model that a chat uses, or null if another program works on it. */
export const modelOf = ({ guest, server, model }) => (guest ? null : [server, model])

/** Whether it is known that the model cannot see. */
export async function isBlind([address, model]) {
  const report = await ask('model', 'check', { address, model, quick: true }).catch(() => null)
  return report?.pictures === false
}
