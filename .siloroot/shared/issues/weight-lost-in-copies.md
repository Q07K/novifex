---
type: issue
status: 해결
created: 2026-12-25
related: [shared/design/app-screens.md, shared/decisions/less-decoration.md]
---

# 디자인 명령을 돌리면 고른 줄의 굵은 글씨가 풀림

## 겪은 일

- `npm run design`을 돌린 뒤 여러 화면에서 고른 대화, 라디오, 카드의 굵은 글씨가 보통 굵기로 돌아감
- 명령을 돌리기 전 그림만 확인해서 놓칠 뻔함. 돌린 뒤의 파일로 그림을 다시 뽑아 비교하다가 찾음

## 원인

- 컴포넌트 복사본에서 굵기만 따로 바꿔 두었음
- 명령은 글꼴과 굵기를 변수에 다시 잇는데, 이때 복사본의 굵기가 컴포넌트의 굵기로 돌아감

## 해결

- 고른 상태를 컴포넌트로 만듦: `Chat row`의 Done, Failed, Queued, Reading에 selected, `List row/Selected`, 굵은 글씨의 `Radio/On`
- 화면 76장을 밝게와 어둡게 다시 뽑아 비교함. 라디오 글씨가 굵어진 22장 말고는 돌리기 전과 똑같음

## 다시 안 나게

- 저장소의 `design/README.md`에 적음: 복사본에서 굵기를 바꾸지 말고 컴포넌트에 상태를 더함
- 그림은 명령을 돌린 뒤의 파일로 확인함
