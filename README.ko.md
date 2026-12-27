[English](README.md) | 한국어

# Novifex

사용자가 직접 운영하는 AI 모델로 동작하는 데스크톱 코딩 에이전트입니다.

**지금은 첫 초안입니다.** 처음부터 끝까지 동작하지만 아직 써 본 사람이 적고, 배포한 버전도 없습니다. 거친 곳이
있을 수 있으니 작업물은 git에 저장해 두고 쓰세요. 지금은 Windows에서만 실행됩니다.

모델 서버는 직접 준비해야 합니다. llama.cpp, vLLM, LM Studio, Ollama처럼 OpenAI 호환 API를 지원하는 서버면
됩니다. Novifex에는 모델이 들어 있지 않고, 계정도 필요 없습니다.

Novifex의 에이전트는 코드를 사용자가 적은 모델 서버로 보냅니다. Claude Code나 Codex에 일을 맡기거나 MCP 서버를
연결하면, 그쪽으로도 코드가 갈 수 있습니다.

## 처음 쓰기

1. Novifex를 열고 서버 주소를 적습니다. 예: `http://localhost:8080/v1`. 앱이 서버에서 모델 목록을 가져오고, 고른
   모델이 도구를 쓸 수 있는지 확인합니다.
2. 폴더를 고르고 할 일을 적습니다.
3. 그 폴더 안의 파일은 스스로 읽고 고칩니다. 명령을 실행하거나, 폴더 밖으로 나가거나, 비밀 값이 들어 있을 만한 파일을
   열 때는 먼저 묻습니다. 채팅마다 더 엄하게 하거나 느슨하게 할 수 있습니다.

**명령은 격리되지 않습니다.** 허락한 명령은 사용자의 Windows 계정으로 할 수 있는 일을 모두 할 수 있습니다.

## 참여하기

모델을 직접 운영하는 분의 이야기가 지금 가장 큰 도움이 됩니다. 어떤 모델과 서버를 쓰는지, 지금 쓰는
코딩 도구의 어떤 점이 불편한지 [토론](https://github.com/Q07K/novifex/discussions)에 남겨 주세요.
비공개 코드와 내부 주소는 빼고 적어 주세요.

이슈, 풀 리퀘스트, 토론은 모두 한국어로 쓰셔도 됩니다. 따로 번역하지 않으셔도 됩니다.

보안 문제는 공개 이슈로 올리지 말고 [비공개로 알려 주세요](https://github.com/Q07K/novifex/security/advisories/new).

## 더 읽을 것

규칙과 명령은 자주 바뀌어서 영어 문서에만 둡니다.

- [직접 빌드하기](README.md#build-it-yourself)
- [기여 방법](CONTRIBUTING.md)
- [디자인 규칙](design/README.md)
- [행동 강령과 신고 방법](CODE_OF_CONDUCT.md) ([한국어 전문](https://www.contributor-covenant.org/ko/version/2/1/code_of_conduct/))
