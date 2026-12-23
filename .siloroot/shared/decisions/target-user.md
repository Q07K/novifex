---
type: decision
status: 제안
created: 2026-12-24
related: []
tags: [사용자, 조사]
---

# 첫 사용자는 클라우드 모델을 못 쓰는 조직의 개발자로 가정하기

## 맥락

- Novifex는 직접 운영하는 모델로 쓰는 코딩 에이전트를 목표로 함. 누가 쓸지는 정하지 않았음
- 사용자를 먼저 정해야 만들 것과 뺄 것을 가를 수 있음
- 2026-12-24에 공개된 이슈, 포럼 글, 공식 문서, 설문을 조사함. 사용자를 직접 만나 보지는 않았음
- 이 문서에서 "창"은 모델이 한 번에 읽을 수 있는 양(컨텍스트), "압축"은 창이 찰 때 앞 대화를 요약해 줄이는 일

결론:

- **불편은 확인됨.** 여러 앱에서 서로 다른 사람이 같은 문제를 신고함
- **누가 가장 필요로 하는지는 가설임.** 사람 수를 보여 주는 자료를 찾지 못함
- **데스크톱 앱이어야 하는지는 확인되지 않음**

## 정한 것 (제안, 아직 확정 아님)

첫 사용자 가설:

> 클라우드 모델을 쓸 수 없는 조직에서, 조직 안의 모델 서버에 자기 PC로 접속해 코딩하는 개발자

- 고른 까닭: 다른 후보는 창을 키우거나 클라우드로 옮겨 불편에서 벗어날 길이 있음. 이 사람은 규정 때문에 클라우드로 옮길 수 없음
- 약한 곳: 직접 신고가 몇 건뿐임. 조직이 새 앱 설치를 허락할지도 모름

### 확정하는 조건

| 확인할 것 | 확정 | 가설을 버림 |
| --- | --- | --- |
| 해당하는 개발자 5명과 직접 이야기 | 3명 이상이 아래 불편 가운데 하나를 최근 한 달 안에 겪음 | 1명 이하 |
| 앱 형태 | 3명 이상이 터미널이나 IDE 확장 대신 데스크톱 앱을 쓰겠다고 하고 까닭을 말함 | 대부분 터미널이나 IDE면 충분하다고 함 |
| 설치 | 2명 이상이 조직 PC에 설치할 길이 있음 | 모두 막힘 |
| 기존 앱과 비교 | 같은 모델과 같은 한도에서 기존 앱이 풀지 못하는 불편이 남음 | 기존 앱이 이미 풀어 줌 |

- 확정과 버림 사이의 결과가 나오면 `제안`으로 두고 더 만나 봄
- 숫자는 판단을 미루지 않으려고 제안한 기준. 통계로 뜻이 있는 표본은 아님

## 버린 것

첫 사용자로 고르지 않았다는 뜻. 써도 되고, 기여도 환영함.

| 후보 | 맞는 점 | 고르지 않은 까닭 |
| --- | --- | --- |
| 작은 창(32K~64K)으로 긴 작업을 하는 개인 | 불편이 가장 자세히 신고됨 | 신고자 여럿이 창을 키워 해결함([64K→96K](https://github.com/anomalyco/opencode/issues/68563), [32K→48K](https://github.com/anomalyco/opencode/issues/69634), [64K→128K](https://github.com/zed-industries/zed/issues/66939)). 창을 못 키우는 사람이 얼마나 되는지 모름 |
| 모델 서버를 따로 두고 다른 PC에서 접속하는 개인 | 연결 불편이 여러 건 있음 | 이미 OpenChamber를 잘 쓰는 사용자가 있음([글](https://news.ycombinator.com/item?id=50378530)) |
| GPU 서버를 나눠 쓰는 작은 팀 | 24명 회사가 장비 두 대로 AI 수요를 감당하는 사례가 있음([글](https://news.ycombinator.com/item?id=48555494)) | 사례가 하나뿐이고 코딩에 쓴다는 말이 없음 |
| 비용을 줄이려는 개인 | 찾기 쉬움 | 장비 값을 되찾기 어렵다는 글([글](https://news.ycombinator.com/item?id=48779473))과 좋은 모델을 쓰는 편이 싸다는 글([글](https://news.ycombinator.com/item?id=50807306))이 있음. 뒤의 글에는 반박도 많음 |
| 로컬 모델을 처음 쓰는 사람 | 설정에서 가장 많이 막힐 것으로 짐작함 | 모델 설치까지 묶은 앱과 겨뤄야 함 |

## 근거

### 확인된 불편

**1. 서버와 연결하는 데서 막힘**

- 사내망 Windows PC에서 내부 모델 서버에 연결하지 못함. 시스템 인증서 설정을 켜서 석 달 뒤 스스로 해결 ([Cline 13592](https://github.com/cline/cline/issues/13592))
- 인터넷이 없는 Windows PC에서 실행 중에 도구를 내려받으려다 실패. 다른 사용자도 인터넷이 끊긴 PC에서 같은 문제를 겪음 ([OpenCode 31734](https://github.com/anomalyco/opencode/issues/31734))
- 직접 등록한 서버의 창 크기를 읽지 못하고 경고 없이 200,000으로 가정함 ([OpenCode 40908](https://github.com/anomalyco/opencode/issues/40908))
- 200K로 띄운 모델이 화면에는 128K로 나오고 고칠 칸이 없음. 2026년 4월 신고이고, 지금 고쳐졌는지는 확인하지 못함 ([Goose 8780](https://github.com/aaif-goose/goose/issues/8780))

**2. 도구 호출이 글자로만 나오고 실행되지 않음**

- 폐쇄망 Windows 10에서 vLLM에 연결했을 때 ([OpenCode 7486](https://github.com/anomalyco/opencode/issues/7486))
- 사내에 배포한 모델에서 Windows는 안 되고 Linux는 됨 ([OpenCode 11091](https://github.com/anomalyco/opencode/issues/11091))
- 서버 쪽 원인도 있음. 코딩 앱 없이 서버에 직접 보낸 요청 100번 가운데 9번이 글자로 샘. 코딩 작업은 아니었음 ([llama.cpp 30118](https://github.com/ggml-org/llama.cpp/issues/30118))

**3. 창이 작으면 긴 작업을 끝내지 못함**

- 같은 작업에서 64K는 압축 23번에 수정 0건, 96K는 압축 2번에 완료. 조건마다 한 번씩만 돌림 ([OpenCode 68563](https://github.com/anomalyco/opencode/issues/68563))
- 다른 사용자의 재현: 32K는 13번 중 2번, 64K는 18번 중 11번 통과. 창 크기 말고 다른 설정도 달랐음 ([댓글](https://github.com/anomalyco/opencode/issues/68563#issuecomment-7523486206))
- Zed는 창이 80K보다 작으면 자동 압축을 지원하지 않음 ([Zed 문서](https://zed.dev/docs/ai/agent-panel#token-usage))

### 첫 사용자 가설의 근거

- 지방정부에서 일하는 사람이 조직이 클라우드 모델을 금지한다고 밝히고 완전한 오프라인 모드를 요청함. 조직에 도입하고 싶다는 뜻이고, 조직에서 쓰고 있다는 말은 아님 ([OpenCode 18492](https://github.com/anomalyco/opencode/issues/18492))
- 폐쇄망, 사내망, 사내 배포 모델에서 나온 신고: 위의 13592, 31734, 7486, 11091
- 13592, 31734, 7486, 11091은 클라우드가 금지됐다고 직접 말하지는 않음. 환경을 보고 짐작한 것
- 위 다섯 건은 모두 닫힌 이슈임. 지금도 겪는지는 최신 버전으로 확인하지 않음

### 반대 근거

- 직장에서 Qwen 3.6 27B를 쓰게 된 개발자가 구현과 디버깅에는 거의 쓸모없다고 함 ([글](https://news.ycombinator.com/item?id=48546844)). 자체 서버인지는 글에 없음. 같은 글타래에 코딩의 90%쯤을 로컬 모델로 한다는 사람도 있음. 앱이 좋아져도 모델 성능이 막을 수 있다는 점은 남음
- 2026년 설문에서 업무에 쓴 모델 회사는 Anthropic 74.6%, OpenAI 74.3%. Alibaba Qwen은 10.1% ([Stack Overflow 2026](https://survey.stackoverflow.co/2026/technology/data)). 직접 운영하는 비율은 나오지 않음
- 창이 작아도 되는 경우가 있음. 한 논문에서 Qwen 3.6 27B는 제한이 없을 때 68.6%, 32K에서 68.2%를 맞힘. 다른 모델은 53.0%에서 40.4%로 떨어짐. 도구가 거의 없는 단순한 실행 환경의 결과라 데스크톱 앱에서도 같다고 볼 수 없음 ([논문](https://arxiv.org/abs/2611.05306))
- 창을 키워도 초과 오류가 남는 앱이 있음. 창 크기보다 앱의 결함일 가능성이 큼 ([Zed 57166](https://github.com/zed-industries/zed/issues/57166))

### 이 조사로 말할 수 없는 것

| 말하면 안 되는 것 | 까닭 |
| --- | --- |
| 이런 사용자가 많다 | 사람 수나 비율을 잰 자료가 없음. 이슈에는 실패한 사람이 몰림 |
| 데스크톱 앱을 원한다 | 로컬 모델 글 하나를 세어 보니 작성자 약 391명 가운데 Pi 40명, OpenCode 25명이 언급하고, OpenCode Desktop, OpenChamber, Goose, Cherry Studio는 0명이었음([글](https://news.ycombinator.com/item?id=48542100)). Claude Code에서 무엇으로 옮겼는지 묻는 12월 글에서는 약 438명 가운데 7명이 OpenChamber를 언급함([글](https://news.ycombinator.com/item?id=51002896)). 낱말을 센 대략값이라 원하지 않는다는 증거도 아님 |
| Windows 사용자가 대부분이다 | 2026년 로컬 모델 관련 이슈를 세어 보니 OpenCode는 Windows가 3분의 1쯤이고 Linux가 더 많음. Cline은 Windows가 40%대. 낱말을 센 대략값 |
| 모델 서버는 보통 다른 PC에 있다 | 주소가 보이는 OpenCode 이슈의 16%쯤만 사설망 주소였음. 낱말을 센 대략값 |
| 연결을 잘하면 오래가는 차별점이 된다 | 몇 달 안에 고쳐진 신고가 여럿임([vLLM](https://github.com/vllm-project/vllm/issues/39043), [Qwen Code](https://github.com/QwenLM/qwen-code/issues/13415), [Cline](https://github.com/cline/cline/issues/13989)) |

- 근거가 GitHub와 Hacker News에 몰려 있음. Reddit은 읽지 못했고, 사내망 사용자는 공개된 곳에 글을 덜 남길 것으로 봄

## 반영

- 코드: 없음
- 문서: 아직. 확정하면 `README.md` 첫 문장을 이 사용자에 맞춰 고침
- 다음 문서: 경쟁 앱과의 차이, 이 앱을 만들 까닭. 이 가설이 틀리면 둘 다 다시 봄
