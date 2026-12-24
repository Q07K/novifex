---
type: decision
status: 확정
created: 2026-12-24
related: [shared/decisions/design-basics.md]
tags: [디자인, 색]
---

# 브랜드 색은 가라앉은 파랑과 모래색

`shared/decisions/design-basics.md`에서 AI가 고른 색 값을 사용자가 다시 정함.

## 맥락

- 처음 색은 강한 파랑(`#1f5fd0`, 어두운 화면 `#7cabff`)이 버튼, 링크, 고른 줄에 모두 쓰여 너무 세게 보임
- 오래 켜 두고 읽는 앱이라 차분한 톤이 필요함

## 정한 것 (@Q07K, 2026-12-24)

다섯 안을 같은 화면에 입혀 견준 뒤 고름.

| 역할 | 변수 | 밝은 화면 | 어두운 화면 |
| --- | --- | --- | --- |
| 프라이머리: 주요 버튼, 체크 상자, 링크, 포커스, 진행 표시 | `accent`, `link`, `focus`, `info` | `#35577e` | `#98b8da` |
| 세컨더리: 고른 줄 | `selected` | `#ebe2d9` | `#3e352a` |
| 배경 | `canvas` | `#fdfbfa` | `#171614` |

- 회색도 모두 따뜻한 쪽으로 바꿈
- 성공, 경고, 위험, 코드 비교의 색은 그대로 둠

## 버린 것

| 안 | 특징 |
| --- | --- |
| 먹색 + 안개 파랑 | 가장 무난하지만 다른 도구와 비슷해 보임 |
| 깊은 청록 + 회청 | 색을 구분하기 어려운 사람에게 성공 표시의 초록과 가까워 보임 |
| 자두 + 연보라 회색 | 취향을 많이 탐. 어두운 화면에서 성공, 위험 색과 가까워 보임 |
| 코코아 + 회청록 | 색을 구분하기 어려운 사람에게 위험 표시의 빨강과 가까워 보임 |

## 근거

- 비슷한 도구의 공개 코드를 읽어 봄. 주요 버튼은 무채색이 많고, 두 번째 버튼은 거의 회색이나 테두리임. 그래서 세컨더리를 조용한 색으로 둠
  - [OpenCode](https://raw.githubusercontent.com/anomalyco/opencode/HEAD/packages/desktop/apps/desktop/assets/theme.json), [Goose](https://raw.githubusercontent.com/block/goose/HEAD/ui/desktop/src/theme/theme-tokens.ts), [Zed](https://raw.githubusercontent.com/zed-industries/zed/main/assets/themes/one/one.json), [VS Code](https://raw.githubusercontent.com/microsoft/vscode/main/extensions/theme-defaults/themes/2026-dark.json)
- 대비를 WCAG 2.2 기준으로 계산함. 버튼 글자는 밝은 화면 7.5:1, 어두운 화면 8.6:1
- 적록 색각 이상을 흉내 내어 계산해도 프라이머리는 성공, 경고, 위험 색과 떨어져 있음

### 감수할 점

- 특정 색이 눈을 덜 피로하게 한다는 장시간 연구는 찾지 못함. 채도를 낮추고 넓은 면을 무채색에 가깝게 둔 것은 [Apple](https://developer.apple.com/design/human-interface-guidelines/color)과 [Google](https://developer.android.com/design/ui/wear/guides/m2-5/styles/color)의 안내를 따른 것임
- 실제 앱으로 오래 써 본 것은 아님. 화면을 만든 뒤 써 보고 다시 봄

## 반영

- 코드: `design/novifex.fig`와 여기서 뽑은 CSS, 값, 그림에 반영함
- 문서: `shared/decisions/design-basics.md`
