---
type: decision
status: 확정
created: 2026-12-25
related: [shared/decisions/design-basics.md, shared/decisions/brand-colours.md, shared/design/app-screens.md]
tags: [디자인, 화면]
---

# 화면에서 장식을 덜어 냄

## 맥락

- 앱의 모든 화면을 처음 그렸을 때, 고른 줄과 탭에 파란 선이 있고 읽기만 하는 것에도 테두리 상자가 많았음
- @Q07K가 이런 활성 테두리를 AI가 만든 티(AI slop)로 봄. 사례를 조사하고, 우리 화면에 입힌 시안을 보며 하나씩 정함

## 정한 것 (@Q07K, 2026-12-25)

AI의 추천을 @Q07K가 받아들임.

| 항목 | 정한 모양 |
| --- | --- |
| 고른 줄, 파일, 표의 줄 | `selected` 배경과 굵은 글자. 색 선 없음 |
| 고른 탭 | 내용과 같은 배경과 굵은 글자. 위쪽 선 없음 |
| 고른 카드 | `selected` 배경, 라디오 단추, 굵은 글자. 테두리 없음 |
| 도구 단계, 할 일 목록, 검사 결과, 서브에이전트 | 상자 없음. 실패한 명령의 출력만 옅은 바탕에 둠 |
| 숫자 | 카드 없이 이름과 값만 둠 |
| 상태 | 아이콘과 낱말. 알약 모양 배경 없음. 평소와 다를 때만 보임 |
| 분류 꼬리표 | 흐린 글자 |
| 알림 띠 | 배경색만. 테두리 없음. 단추에는 할 일을 적음 |
| 설명 | 제목을 되풀이하는 것은 제목에 합침. 보안, 권한, 되돌릴 수 없는 일의 설명은 남김 |
| 아이콘 | 메뉴와 단추에는 둠. 설정 항목 옆의 장식은 뺌 |

- 그대로 두는 것: 따뜻한 배경, 색 값, 메뉴 아이콘, 키보드 포커스 표시
- 상자를 쓰는 곳: 메시지, 코드, 고르거나 답하거나 글을 넣는 것. 상자 안에서는 코드와 입력칸만 상자로 둠

## 버린 것

| 안 | 버린 까닭 |
| --- | --- |
| 고른 줄에 색 선을 남김 | 다섯 곳이 AI 티로 꼽음. Primer, Fluent, WinUI는 쓰지만 모두 짧거나 떨어진 모양임 |
| 배경색만으로 고른 것을 표시 | 우리 색으로는 옆 색과 차이가 작아 찾기 어려움. 그래서 굵은 글자를 더함 |
| 무채색 배경 | 크림색 배경도 사례에 나오지만 세리프 제목, 테라코타 강조색과 함께일 때의 이야기임. 우리는 둘 다 쓰지 않음 |
| 메뉴 아이콘까지 빼기 | 접은 메뉴와 상태를 알아보는 데 쓰임 |

## 근거

- 공개된 글, 검사 도구, 저장소에서 사례를 모음. 숫자는 서로 베끼지 않은 출처의 수

| 사례 | 출처 수 |
| --- | --- |
| 카드 한쪽의 색 띠 | 23 |
| 뜻 없는 배지, 알약, 상태 점 | 17 |
| 무엇이든 카드로 감싸기 | 14 |
| 모든 이름 옆의 아이콘 | 10 |
| 큰 숫자 카드 | 10 |
| 뻔한 것을 설명하는 문구 | 9 |
| 고른 줄의 왼쪽 색 막대 | 5 |
| 고른 카드의 색 테두리 | 3 |
| 고른 탭의 색 선 | 1 |

- 대표 출처: [Design slop](https://adriankrebs.ch/blog/design-slop/), [Impeccable](https://impeccable.style/slop/side-tab/), [Signs of vibe-coded UI](https://www.thefountaininstitute.com/blog/signs-vibe-coded-ui)
- 다른 앱: Zed는 줄과 탭 모두 배경만 바꿈([줄](https://raw.githubusercontent.com/zed-industries/zed/main/crates/ui/src/components/list/list_item.rs), [탭](https://raw.githubusercontent.com/zed-industries/zed/main/crates/ui/src/components/tab.rs)). Material은 배경과 굵은 글자를 씀
- 색만으로 상태를 알리지 않는다는 WCAG 2.2의 [1.4.1](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html)을 따름

### 감수할 점

- 탭의 선과 카드 테두리를 AI 티로 꼽은 출처는 적음. 줄과 모양을 맞추려고 함께 바꿈
- 굵은 글자는 너비를 바꿈. 줄과 탭의 너비를 고정해 흔들리지 않게 함
- 고른 줄의 배경은 옆 바탕과 차이가 작음. 밝은 화면 1.16:1, 어두운 화면 1.40:1(사이드바 바탕 `surface` 기준). 비슷한 차이에서 고른 줄을 찾기 어려웠다는 [사례](https://github.com/agent-of-empires/agent-of-empires/pull/3917)가 있어 굵은 글자에 기댐
- 실제 앱으로 써 본 것은 아님. 고른 줄이 잘 안 보이면 `selected`를 더 진하게 하는 것부터 봄

## 반영

- 디자인: `design/novifex.fig`의 공통 컴포넌트와 모든 화면, `design/rules.md`의 "Not used" 절에 반영함(2026-12-25)
- 화면 목록: `shared/design/app-screens.md`
- 앱 코드: 아직
