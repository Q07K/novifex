---
type: design
status: 제안
created: 2026-12-25
related: [shared/requirements/first-full-app.md, shared/plans/first-full-app.md, shared/decisions/less-decoration.md, shared/decisions/design-basics.md, shared/decisions/brand-colours.md, shared/design/engine-layers.md]
tags: [화면, 디자인, OpenPencil]
---

# 앱의 화면과 기능 목록

`shared/requirements/first-full-app.md`의 기능을 모두 화면으로 그림. 그림은 `design/novifex.fig` 하나에 있고, 여기는 어느 기능이 어느 화면에 있는지와 화면을 그리며 정한 것.

## 한눈에

- 기능 123개, 화면 36개. 다른 상태까지 세면 그림 76장
- 공통 컴포넌트(누른 모양 같은 상태까지 세면 164개)로 그림. 컴포넌트를 고치면 쓰인 화면이 모두 따라 바뀜. 22 터미널은 창 단추만 컴포넌트를 씀
- 기능 목록은 `shared/ideas/`의 문서에서 뽑음. 화면에 그렸다고 만들기로 확정한 것은 아님
- 화면 속 이름, 숫자, 모델은 모두 예시
- 처음에 있던 와이어프레임 다섯 장은 이 화면들로 바꾸고 디자인 파일에서 뺌

## 정한 것

| 정한 것 | 누가 |
| --- | --- |
| 디자인은 OpenPencil 파일로만 만들고 저장소에 공개함 | @Q07K, 2026-12-25 |
| 모든 기능을 화면으로 그리고 공통 컴포넌트로 만듦 | @Q07K, 2026-12-25 |
| 고른 것의 색 선, 읽기만 하는 상자, 알약, 숫자 카드를 뺌: `shared/decisions/less-decoration.md` | @Q07K, 2026-12-25 |
| 화면의 배치, 문구, 예시 | AI의 제안 |

## 화면을 그리며 AI가 고른 것

써 보고 바꿀 수 있음.

| 고른 것 | 까닭 |
| --- | --- |
| 파일 고치기도 처음에는 물어봄 | 명령이 격리되지 않은 상태라 조심하는 쪽을 기본으로 둠 |
| 승인 요청은 입력창 바로 위에 하나씩 | 대화를 올려 읽어도 가려지지 않음 |
| 한 화면에 파란 주요 단추는 하나 | 지금 할 일이 하나로 보임 |
| 컨텍스트 사용량은 답에 남겨 둔 몫을 뺀 크기로 잼 | 100%가 실제로 더 못 보내는 때와 같아짐 |
| 멈춰서 사람이 필요한 대화는 목록 맨 위 "Waiting for you"에 모음 | 여러 대화를 돌릴 때 놓치지 않음 |
| 서버와 모델의 상태는 문제가 있을 때만 보임 | 늘 켜진 표시는 아무것도 알려 주지 않음 |

## 앱 코드의 이름과 맞추기

앱을 만드는 쪽은 `src/ui`의 이름을 쓸 예정(아직 저장소에 없음). 디자인의 이름과 이렇게 이어짐.

| `src/ui` | 디자인 파일의 컴포넌트 |
| --- | --- |
| Button | Button/Primary, Secondary, Danger, Ghost, Icon, Small. 아이콘만 있으면 Icon button |
| Field | Input, Select, Search field, Text area |
| Check | Checkbox, Radio, Switch |
| Badge | Badge. 아이콘과 낱말만. 배경 없음 |
| Banner | Banner/Info, Success, Warning, Error. 테두리 없음 |
| Dialog | Dialog, Dialog shell |
| Menu | Menu, Menu item, Menu label, Menu line |
| Empty | Empty state |
| Pane | Pane header, Tab bar, Tab |

- 검사가 통과했는지 보이는 디자인의 Check/Passed, Failed, None은 `src/ui`의 Check와 다른 것. 앱에서는 이름을 다르게 지어야 함

## 아직 정하지 않은 것

- 파일 고치기의 기본값: 물어보기로 그림. 저절로 허용으로 바꿀지
- 평가 결과를 나누는 곳: 지금은 파일로 저장까지만 그림. 어디에 올릴지는 비워 둠
- 실제 앱의 크기를 줄였을 때: 1280×800으로 그림(떼어 낸 창은 480×640). 더 좁은 창에서 목록과 옆 칸을 접는 모양은 그리지 않음
- 한국어 화면 문구: 앱의 글은 영어로만 그림

## 알고 남겨 둔 것

앱으로 만들 때 함께 정하면 되는 작은 것.

| 화면 | 남은 것 |
| --- | --- |
| 40, 41, 45 | 입력창이 좁아 컨텍스트 사용량을 "38%"로만 적음. 다른 화면은 "38% of context" |
| 40 다시 고르기 | 메모의 자리를 다시 고르기 전이라 누를 수 있는 주요 단추가 없음 |
| 05 | 탭과 본문 제목이 같은 말을 되풀이함 |
| 30 | 메모 두 개가 다른 파일에 있어 "2 notes in 2 files"라고 적음. 다른 화면은 메모 수만 적음 |
| 18 | 알림(Toast)에 단추 자리가 하나뿐임. 닫기 단추를 위에 따로 얹음 |

## 화면

| 번호 | 화면 | 디자인 파일의 이름 | 그려 둔 다른 상태 | 주로 쓰는 컴포넌트 |
| --- | --- | --- | --- | --- |
| 01 | 연결하기 | 01 Connect | no answer | Button, Input, Select |
| 02 | 연결 진단 | 02 Connection check | failed | Badge, Banner, Button, Code block, Input, Setting row |
| 03 | 새 대화 | 03 New conversation | setup failed<br>not Git | Banner, Button, Card, Composer, Notice, Radio, Select, Setting row, Step |
| 04 | 모델 서버와 모델 표 | 04 Model servers |  | Badge, Button, List row, Pane header, Select, Setting row, Switch, Table row, Tag |
| 05 | 모델 평가 | 05 Evaluation |  | Button, Metric, Pane header, Select, Table row |
| 06 | 평가 실행 기록 | 06 Evaluation run | sharing | Badge, Button, Code block, Dialog shell, Input, Notice, Pane header, Segment, Segmented control, Select, Step, Switch |
| 07 | 역할마다 모델 | 07 Models by role | outside model asked | Button, Dialog shell, Pane header, Segment, Segmented control, Select, Table row, Tag |
| 08 | 에이전트 고르기 | 08 Choose an agent | not ready | Banner, Button, Card, Composer, Radio, Select, Table row |
| 09 | 다른 에이전트로 일하기 | 09 Another agent at work | after a restart | Badge, Button, Composer, Message, Pane header, Request, Step |
| 10 | 일하는 중 | 10 Working |  | Activity, Button, Composer, File row, Message, Queued message, Select, Step, To the end, To-do, To-do list |
| 11 | 승인과 질문 | 11 Needs input | blocked command<br>question | Button, Composer, File row, Message, Question, Radio, Request, Select, Step, To-do, To-do list |
| 12 | 컨텍스트 사용량과 요약 | 12 Context | after a summary | Activity, Button, Composer, Message, Notice, Pane header, Select, Step |
| 13 | 끝남과 확인 | 13 Finished | check failed<br>not checked | Activity, Button, Check, Code block, Composer, File row, Message, Queued message, Select, Step, To-do, To-do list |
| 14 | 멈춤과 이어서 하기 | 14 Stopped | after a restart | Button, Composer, File row, Message, Request, Select, Step, To-do, To-do list |
| 15 | 사이드 채팅과 인용 | 15 Side chat and quotes | part of the conversation<br>skills menu | Activity, Banner, Button, Check, Composer, Menu, Menu item, Menu label, Message, Note, Note tray, Notice, Quote, Select, Selection bar, Step |
| 16 | 포크와 되돌리기 | 16 Branch and restore | fork<br>files restored | Banner, Button, Check, Composer, Dialog shell, Message, Message actions, Notice, Radio, Select, Step, Text area, Tooltip |
| 17 | 서브에이전트 | 17 Subagents | reports | Button, Composer, Menu, Menu item, Menu label, Menu line, Message, Message actions, Request, Select, Step, Subagent |
| 18 | 서버와 엔진 문제 | 18 Engine problems | server not answering<br>engine cannot start<br>versions do not match | Button, Composer, Empty state, Message, Queued message, Request, Select, Step, Toast |
| 19 | 일 맡기기 | 19 Hand off a task | list<br>change model | Activity, Button, Card, Check, Composer, Dialog shell, Input, Message, Pane header, Radio, Select, Step |
| 20 | 화면 나누기 | 20 Split panes | dragging a tab | Activity, Button, Check, Composer, Drop zone, Menu, Menu item, Menu line, Message, Request, Select, Step |
| 21 | 떼어 낸 창 | 21 Separate window | open in another window<br>used by the terminal | Activity, Button, Composer, Message, Pane header, Request, Select, Step |
| 22 | 터미널 CLI | 22 Terminal |  | Window controls |
| 30 | 바뀐 코드 검토 | 30 Review changes |  | Button, Check, Comment, Diff half, File row, Note tray, Pane header, Selection bar |
| 31 | 커밋 | 31 Commit | a hook changed | Button, Check, Code block, Composer, File row, Message, Request, Select, Step |
| 32 | 워크트리 | 32 Worktrees | setup failed<br>delete | Button, Card, Check, Composer, Dialog shell, List row, Message, Queued message, Radio, Select, Step, Table row |
| 40 | 화면 미리보기 | 40 Preview | several picked<br>pick again | Banner, Button, Composer, Message, Note, Note tray, Page bar, Pin, Radio, Select, Selection, Selection bar, Step |
| 41 | 에이전트가 쓰는 브라우저 | 41 Agent in the browser | you took over | Button, Composer, List row, Message, Page bar, Radio, Select, Selection, Step, Table row |
| 42 | 디자인 캔버스 | 42 Canvas | dragging | Button, Chip, Composer, Drop zone, Layer, Note, Pane header, Pin, Property, Radio, Select, Selection, Selection bar |
| 43 | 전후 비교와 검사 | 43 Compare and check | still failing | Banner, Button, Finding, List row, Radio, Selection, Slider |
| 44 | 디자인 라이브러리 | 44 Design library | no design system | Button, Library card, List row, Pane header, Segment, Segmented control |
| 45 | 아티팩트 | 45 Artifact | older version | Banner, Button, Composer, List row, Message, Select, Selection, Selection bar, Step |
| 50 | 확장 목록 | 50 Extensions | none yet | Badge, Button, Empty state, List row, Metric, Pane header, Search field, Segment, Segmented control, Setting row, Switch, Table row |
| 51 | 확장 설치 전 확인 | 51 Install | command failed | Badge, Button, Code block, Dialog shell, List row, Metric, Pane header, Search field, Segment, Segmented control, Setting row, Step, Switch, Table row |
| 52 | 권한과 격리 | 52 Permissions |  | Banner, Button, Finding, Pane header, Segment, Segmented control, Setting row, Switch, Table row |
| 53 | 기억과 규칙 | 53 Memory and rules | memory on | Badge, Banner, Button, Code block, List row, Pane header, Question, Setting row, Switch, Text area |
| 54 | 일반 설정 | 54 General |  | Card, Key, Pane header, Radio, Setting row, Switch, Table row |

## 기능이 있는 화면

### 연결해서 바로 쓰기

- 근거: `shared/ideas/model-connection.md`

| 기능 | 화면 |
| --- | --- |
| 주소, 키, 모델만 넣고 시작 | 01 연결하기 |
| 실제 컨텍스트 크기 확인. 모르면 시작하지 않고 물음 | 02 연결 진단 |
| 도구 호출이 되는지 작은 요청으로 확인 | 02 연결 진단 |
| 한 번에 처리하는 요청 수 확인 | 02 연결 진단, 04 모델 서버와 모델 표 |
| 추론 필드 이름 확인 | 02 연결 진단, 04 모델 서버와 모델 표 |
| 인증서와 프록시: 시스템 인증서 쓰기 | 02 연결 진단, 04 모델 서버와 모델 표 |
| 안 되면 서버에서 바꿀 설정을 알려 줌 | 02 연결 진단 |
| llama.cpp에서 다른 대화가 섞일 수 있다는 안내 | 02 연결 진단 |

### 모델 계층

- 근거: `shared/ideas/model-layer.md`

| 기능 | 화면 |
| --- | --- |
| 서버와 모델 여러 개 두고 고르기 | 04 모델 서버와 모델 표, 10 일하는 중 |
| 바깥 게이트웨이도 서버 주소로 받기. 자동 라우팅은 첫 앱에 없음 | 04 모델 서버와 모델 표 |

### 프로젝트와 역할마다 모델

- 근거: `shared/ideas/model-per-role.md`

| 기능 | 화면 |
| --- | --- |
| 범위 고르기: 모든 프로젝트, 이 프로젝트만 | 07 역할마다 모델 |
| 역할마다 모델과 그 값이 어디서 왔는지: 새 채팅, 찾아보기, 검토, 제목 짓기, 이어받은 일(잠김) | 07 역할마다 모델 |
| 채팅과 다른 모델이면 캐시를 함께 쓰지 못한다고 보임 | 07 역할마다 모델, 19 일 맡기기 |
| 외부 모델이면 코드가 외부 회사로 나간다고 보임. 저장소 설정만으로는 켜지 않고 한 번 물음 | 07 역할마다 모델 |
| 일 맡기기: 새로 시작, 대화를 이어받기 가운데 고르기 | 19 일 맡기기 |
| 맡긴 일의 목록: 하는 일, 실제로 돈 모델, 그 까닭, 컨텍스트 사용량, 멈춤 | 19 일 맡기기 |
| 채팅 도중에 모델을 바꾸면 다시 읽어 느려진다고 먼저 알림 | 19 일 맡기기 |

### 다른 CLI 쓰기

- 근거: `shared/ideas/other-agent-clis.md`

| 기능 | 화면 |
| --- | --- |
| 새 채팅에서 Novifex, Codex, Claude Code 가운데 고르기. 연 뒤에는 바꾸지 않음 | 08 에이전트 고르기 |
| 깔려 있지 않거나 로그인하지 않았으면 고를 수 없게 하고 까닭을 보임 | 08 에이전트 고르기 |
| 바깥 회사로 코드가 나가는 채팅을 분명히 표시 | 08 에이전트 고르기, 09 다른 에이전트로 일하기 |
| 첫 지시 지키기, 대화 줄이기, 권한 규칙이 걸리지 않는다고 알림 | 08 에이전트 고르기, 09 다른 에이전트로 일하기 |
| 그 CLI의 승인 요청을 우리 화면에서 허락하거나 거절 | 09 다른 에이전트로 일하기 |
| 도중에 멈추기, 껐다 켜도 이어 열기 | 09 다른 에이전트로 일하기 |

### 공용 프롬프트와 모델 표

- 근거: `shared/ideas/prompt-and-model-profiles.md`

| 기능 | 화면 |
| --- | --- |
| 모델마다 다른 값의 표: 컨텍스트, 출력 한도, 지난 생각, 샘플링, 출력 모양 강제, 덧붙일 문장 | 04 모델 서버와 모델 표 |
| 값마다 어디서 왔는지 보이기: 사용자, 서버, 배움, 내장 표 | 04 모델 서버와 모델 표 |
| 늘 실리는 것의 크기를 4,000토큰과 견주기 | 12 컨텍스트 사용량과 요약 |
| 깨진 도구 호출을 고치거나 돌려주기. 잘린 호출은 실행하지 않음 | 14 멈춤과 이어서 하기 |

### 모델 평가

- 근거: `shared/ideas/model-evaluation.md`

| 기능 | 화면 |
| --- | --- |
| 속도: 첫 글자까지, 읽기, 쓰기 | 05 모델 평가 |
| 정해진 과제 점수와 실제 작업 기록을 나눠 보이기 | 05 모델 평가 |
| 내 과제 10개 | 05 모델 평가 |
| 모델, 양자화, 서버와 버전, 컨텍스트, 파서, 앱 버전, 캐시 재사용을 함께 적기 | 06 평가 실행 기록 |
| 요청, 답, 도구 결과, 걸린 시간의 기록 | 06 평가 실행 기록 |
| 다른 모델이나 설정으로 다시 돌리기 | 06 평가 실행 기록 |
| 기능마다 끄는 스위치로 견주기 | 06 평가 실행 기록 |
| 공유는 기본 꺼짐. 보낼 내용을 먼저 보임 | 06 평가 실행 기록 |

### 창 나누기와 떼어 내기

- 근거: `shared/ideas/windows-and-panes.md`

| 기능 | 화면 |
| --- | --- |
| 왼쪽 목록: 프로젝트와 채팅, 맨 위에 "나를 기다림" | 03 새 대화, 10 일하는 중, 20 화면 나누기 |
| 채팅 상태: 쉬는 중, 줄 서는 중(몇 번째), 읽는 중, 쓰는 중, 입력 필요, 끝남, 실패 | 10 일하는 중, 11 승인과 질문, 20 화면 나누기 |
| 탭을 좌우나 위아래로 나눔. 놓기 전에 자리를 미리 보임 | 20 화면 나누기 |
| 끌지 않고 메뉴와 단축키로 나누기, 옮기기, 닫기, 새 창 | 20 화면 나누기 |
| 탭을 앱 밖에 놓으면 새 창. 채팅과 승인만 있는 가벼운 창 | 21 떼어 낸 창 |
| 다른 창에서 연 채팅은 읽기만. "여기서 입력" 단추 | 21 떼어 낸 창 |
| 다른 프로그램(CLI)이 쓰는 채팅은 읽기만 | 21 떼어 낸 창 |
| 작업 중에 보낸 말: 지금 끼워 넣기, 끝나면 보내기. 줄에 선 말 고치기와 빼기 | 10 일하는 중 |
| 위를 읽는 중이면 "맨 아래로" 단추 | 10 일하는 중 |
| 도구 실행은 한 줄로 접고 실패만 펼침 | 10 일하는 중 |
| 화면에 없는 채팅의 알림 | 18 서버와 엔진 문제, 54 일반 설정 |

### 포크, 사이드 채팅, 인용

- 근거: `shared/ideas/conversations.md`

| 기능 | 화면 |
| --- | --- |
| 지난 말을 고쳐 다시 보내기 | 16 포크와 되돌리기 |
| 포크: 지금 폴더, 새 워크트리, 그때로 되돌리기 가운데 고르기 | 16 포크와 되돌리기 |
| 사이드 채팅: 어디까지 아는지 보임, 읽기와 검색만, 줄 서면 대기 중 | 15 사이드 채팅과 인용 |
| 자리가 모자라 일부만 넘겼을 때 알림 | 15 사이드 채팅과 인용 |
| "본 대화로 가져가기"를 눌러야 인용으로 들어감 | 15 사이드 채팅과 인용 |
| 고르면 인용, 사이드 채팅에서 묻기, 메모로 모으기 | 15 사이드 채팅과 인용, 30 바뀐 코드 검토, 40 화면 미리보기, 42 디자인 캔버스, 45 아티팩트 |
| 메모를 입력창 위에 모아 한 번에 보내기 | 15 사이드 채팅과 인용, 30 바뀐 코드 검토, 40 화면 미리보기 |
| 다시 켜면 "이어서 하기" | 14 멈춤과 이어서 하기 |

### 서브에이전트와 채팅끼리 말 보내기

- 근거: `shared/ideas/subagents.md`

| 기능 | 화면 |
| --- | --- |
| @explore와 @review 부르기 | 17 서브에이전트 |
| 진행을 접었다 펼침. 단계 수와 누가 묻는지 보임 | 17 서브에이전트 |
| 보고: 확인한 것과 확인하지 못한 것 | 17 서브에이전트 |
| 다른 채팅에서 온 글은 "사용자가 쓴 것이 아님"으로 표시 | 17 서브에이전트 |
| "이 대화로 보내기" | 17 서브에이전트 |

### 작은 컨텍스트에서 이어 가기, 캐시

- 근거: `shared/ideas/context-and-cache.md`

| 기능 | 화면 |
| --- | --- |
| 컨텍스트 사용량을 시스템, 도구, 규칙, 대화, 답 자리로 나눠 보임 | 12 컨텍스트 사용량과 요약 |
| 다시 쓴 토큰과 새로 읽은 토큰. 모르면 "모름" | 12 컨텍스트 사용량과 요약 |
| 읽는 동안의 진행률과 줄 서서 기다린 시간 | 10 일하는 중, 12 컨텍스트 사용량과 요약 |
| 첫 지시와 금지 사항을 원문 그대로 지킴 | 12 컨텍스트 사용량과 요약 |
| 비우기와 요약이 일어난 자리, 진행 메모, 전체 기록 파일 | 12 컨텍스트 사용량과 요약 |

### 일을 끝까지 하게 붙잡기 (AI가 더한 제안)

- 근거: `shared/ideas/finish-the-work.md`

| 기능 | 화면 |
| --- | --- |
| 할 일 목록. 사람이 고칠 수 있음 | 10 일하는 중, 13 끝남과 확인 |
| 끝났다고 하면 확인 명령을 돌림: 통과, 실패, 확인 안 됨 | 13 끝남과 확인, 30 바뀐 코드 검토 |
| 되풀이를 알아채 멈추고 까닭을 보임 | 14 멈춤과 이어서 하기 |

### 대화가 끝나도 남는 기억

- 근거: `shared/ideas/project-memory.md`

| 기능 | 화면 |
| --- | --- |
| 프로젝트 규칙(AGENTS.md)을 읽고, 1,000토큰을 넘으면 알림 | 53 기억과 규칙 |
| 이 작업의 파일: 할 일, 진행 메모, 전체 기록 | 12 컨텍스트 사용량과 요약 |
| 자동 기억: 기본 꺼짐. 저장 전에 출처를 보여 주고 승인받음 | 53 기억과 규칙 |
| 기억을 열어 보고 고치기. 다음 대화부터 반영 | 53 기억과 규칙 |

### 바뀐 코드 검토 (AI가 더한 제안)

- 근거: `shared/ideas/review-changes.md`

| 기능 | 화면 |
| --- | --- |
| 파일별로 바뀌기 전과 후를 나란히 | 30 바뀐 코드 검토 |
| 줄마다 댓글. 모아서 한 번에 보내기 | 30 바뀐 코드 검토 |
| 파일마다 그대로 두기와 되돌리기 | 30 바뀐 코드 검토 |
| 확인 명령의 결과를 같은 화면에 | 30 바뀐 코드 검토 |

### 되돌리기와 워크트리

- 근거: `shared/ideas/worktrees-and-checkpoints.md`

| 기능 | 화면 |
| --- | --- |
| 메시지 직전으로 되돌리기. 되돌리기도 다시 되돌림 | 16 포크와 되돌리기 |
| 8MB 넘는 새 파일은 뺐다고 알림. git이 아니면 처음에 알림 | 16 포크와 되돌리기, 03 새 대화 |
| 새 채팅을 워크트리로 시작. 준비 명령이 실패하면 시작하지 않음 | 03 새 대화, 32 워크트리 |
| 같은 폴더를 쓰는 채팅이 있으면 기다리기와 워크트리 가운데 고르기 | 32 워크트리 |
| 지우기 전에 저장 안 한 변경, 올리지 않은 커밋, 무시 파일을 보임 | 32 워크트리 |

### 가드레일과 구성 관리

- 근거: `shared/ideas/guardrails-and-policy.md`

| 기능 | 화면 |
| --- | --- |
| 권한 규칙: 묻기, 허용, 막기 | 52 권한과 격리 |
| 승인: 명령, 바깥 네트워크, .env 읽기 | 11 승인과 질문 |
| 명령 격리의 상태. 없으면 없다고 보임 | 52 권한과 격리, 11 승인과 질문 |
| 막힌 명령: 무엇이 막혔고 무엇을 요청하면 되는지 | 11 승인과 질문 |
| 비밀값 가리기 | 52 권한과 격리, 11 승인과 질문 |
| 탐지 모델 (선택) | 52 권한과 격리 |
| 바꿀 수 있는 기본값과 넘을 수 없는 제한을 나눔 | 52 권한과 격리 |
| 커밋은 승인받아 함. git 훅이 바뀌었으면 멈추고 물음 | 31 커밋 |

### 앱 안에서 요소를 골라 디자인하기

- 근거: `shared/ideas/design-in-app.md`

| 기능 | 화면 |
| --- | --- |
| 돌아가는 화면에서 요소 하나, 여러 개, 네모로 고르기 | 40 화면 미리보기 |
| 캔버스에서 고르고 댓글 달고 끌기 | 42 디자인 캔버스 |
| 바깥 요소와 안쪽 요소로 옮기기 | 40 화면 미리보기 |
| 고른 조각에 어디, 무엇, 메모를 담음 | 40 화면 미리보기, 42 디자인 캔버스 |
| 고친 뒤 자리가 안 맞으면 다시 고르게 함 | 40 화면 미리보기 |
| 글자, 색, 간격은 사람이 바로 고침 | 42 디자인 캔버스 |
| 바꾸기 전과 후를 나란히. 부탁 한 번이 되돌리기 한 번 | 43 전후 비교와 검사 |

### 디자인 스킬, 템플릿, 디자인 시스템

- 근거: `shared/ideas/design-skills.md`

| 기능 | 화면 |
| --- | --- |
| 스킬 다섯: 방향 잡기, 화면 만들기, 디자인 시스템 뽑기, 검사와 고치기, 조절판 | 44 디자인 라이브러리 |
| 템플릿 일곱과 중립 테마 셋 | 44 디자인 라이브러리 |
| DESIGN.md와 tokens.css | 44 디자인 라이브러리 |
| 기본 제공, 사용자, 프로젝트의 세 층. 출처, 라이선스, 버전 | 44 디자인 라이브러리 |
| 모델 없이 도는 검사. 심한 것부터 다섯 개 | 43 전후 비교와 검사 |
| 조절판: 슬라이더로 값 바꾸기. 모델을 부르지 않음 | 43 전후 비교와 검사 |
| / 명령으로 부르기 | 15 사이드 채팅과 인용, 44 디자인 라이브러리 |

### 앱 안 브라우저 사용

- 근거: `shared/ideas/in-app-browser.md`

| 기능 | 화면 |
| --- | --- |
| 에이전트가 읽고 누르고 입력함. 한 일을 기록으로 보임 | 41 에이전트가 쓰는 브라우저 |
| 로그인 없는 별도 프로필, 정해진 동작만 | 41 에이전트가 쓰는 브라우저 |
| 멈추고 사람이 넘겨받기 | 41 에이전트가 쓰는 브라우저 |

### 아티팩트

- 근거: `shared/ideas/artifacts.md`

| 기능 | 화면 |
| --- | --- |
| HTML, SVG, Mermaid, Markdown을 옆에서 보기 | 45 아티팩트 |
| 버전을 앞뒤로 넘기기 | 45 아티팩트 |
| 옛 버전을 보고 고친 것이면 저장하지 않고 다시 읽게 함 | 45 아티팩트 |
| 인터넷과 앱 기능이 막힌 화면이라고 보임 | 45 아티팩트 |

### 플러그인, 스킬, MCP

- 근거: `shared/ideas/extensions.md`

| 기능 | 화면 |
| --- | --- |
| 설치한 것의 목록, 켜고 끄기, 상태 | 50 확장 목록 |
| 컨텍스트에서 차지하는 비율 | 50 확장 목록, 51 확장 설치 전 확인 |
| 설치 전에 실행할 명령과 빠지는 기능을 다 보이고 확인받음 | 51 확장 설치 전 확인 |
| 필요한 도구만 찾아 부르기 | 50 확장 목록 |

### 터미널에서 쓰는 CLI

- 근거: `shared/ideas/terminal-cli.md`

| 기능 | 화면 |
| --- | --- |
| novifex run, 터미널에서 승인 | 22 터미널 CLI |
| --json | 22 터미널 CLI |
| 물을 사람이 없으면 거절하고 결과에 적음 | 22 터미널 CLI |
| 앱에서 하던 대화를 터미널에서 이어 감 | 22 터미널 CLI, 21 떼어 낸 창 |

### 앱과 엔진

- 근거: `shared/decisions/app-starts-the-cli.md`

| 기능 | 화면 |
| --- | --- |
| 서버가 답하지 않음. 쓴 글은 남음 | 18 서버와 엔진 문제 |
| 엔진이 멈춤: 돌던 대화를 표시하고 "이어서 하기" | 18 서버와 엔진 문제 |
| 연달아 세 번 멈추면 더 띄우지 않고 알림 | 18 서버와 엔진 문제 |
| 앱과 엔진의 버전이 다르면 일하지 않고 알림 | 18 서버와 엔진 문제 |
| 밝은 화면, 어두운 화면, 시스템 설정 따르기 | 54 일반 설정 |
| 단축키 보기 | 54 일반 설정 |
