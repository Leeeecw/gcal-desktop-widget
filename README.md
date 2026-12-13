# 월간 캘린더

Windows 10·11 x64용 Google 캘린더 위젯입니다. 기본 캘린더 하나를 표시합니다. 일정은 PC의 현지 시간으로 보입니다.

## 실행하기

- 설치하려면 `windows-installer` 압축 안의 `*-setup.exe`를 실행하세요. 설치 없이 쓰려면 `windows-exe` 안의 `gcal-desktop-widget.exe`만 원하는 폴더에 두고 실행하세요. 두 파일 중 하나만 선택하세요.
- [GitHub Actions의 Windows 작업](https://github.com/Leeeecw/gcal-desktop-widget/actions/workflows/windows-build.yml)에서 최신 소스와 일치하는 성공한 빌드를 선택하고 **Artifacts**에서 받습니다. 개인용 서명 없는 빌드입니다. WebView2 런타임이 필요합니다.
- 서명된 GitHub Releases의 NSIS 설치판(`*-setup.exe`)은 시작할 때 새 버전을 자동으로 확인하며, 트레이 메뉴의 **업데이트 확인**으로 수동 확인할 수도 있습니다. 새 버전이 있으면 상단 배너의 **업데이트**로 내려받아 설치합니다(포터블 `gcal-desktop-widget.exe` 및 서명 키가 없는 개발용 빌드 제외).
- 바탕화면에서 위젯을 찾기 어려우면 알림 영역의 흑백 달력 아이콘을 클릭하세요. 우클릭 후 **표시/복구**를 선택하거나 실행 파일을 한 번 더 열어도 됩니다. 다른 창으로 전환하면 위젯이 다시 뒤로 갑니다.
- 상단의 연·월과 **오늘** 사이 빈 곳을 잡아 이동하고 가장자리나 모서리를 끌어 크기를 바꿉니다. 자물쇠를 누르면 위치와 크기가 잠깁니다. 자동 실행과 종료는 트레이 메뉴에 있습니다.

## 달력 조작과 배경

- 상단의 **연·월**을 한 번 눌러 1~12월 중 원하는 달로 이동합니다. 화살표로 연도를 넘기거나 숫자를 직접 입력할 수 있습니다. **이번 달**을 누르면 현재 월로 돌아옵니다.
- 상단의 반원 아이콘 **배경 설정**에서 배경 투명도를 0~100%로 바꿀 수 있습니다. **완전 투명**을 선택해도 글자와 일정은 남습니다. 밝은 배경에는 라이트 테마가, 어두운 배경에는 다크 테마가 잘 보입니다. 투명도와 테마는 이 PC에 자동 저장됩니다. 초기값은 30%와 시스템 테마입니다.
- 날짜·일정 막대·날짜별 목록 항목은 **더블클릭**으로 엽니다. 키보드로는 Tab으로 이동한 다음 Enter나 스페이스를 누르세요. 상단 버튼과 대화창의 조작 버튼은 한 번만 누르면 됩니다.

## 음력과 대한민국 공휴일

- 날짜 옆의 작은 숫자는 음력 월과 일입니다. **윤6.1**은 윤6월 초하루입니다. 날짜에 마우스를 올리거나 날짜를 더블클릭하면 음력과 공휴일 이름을 확인할 수 있습니다. 로그인하지 않아도 표시됩니다.
- 빨간색 공휴일은 Google에 저장되지 않으며 일정 수에 포함되지 않습니다. 창이 좁아 이름이 줄어들면 날짜 위에 마우스를 올리세요. **+숫자**는 그날의 접힌 Google 일정 수입니다.
- [한국 음력 변환 라이브러리](https://github.com/usingsky/korean_lunar_calendar_js)를 사용하며 양력 2050년 12월까지 지원합니다. [한국천문연구원 월력요항](https://astro.kasi.re.kr/kor/life/post/calendarData?year=2027)과 [관공서의 공휴일에 관한 규정](https://www.law.go.kr/법령/관공서의공휴일에관한규정)을 기준으로 2000~2050년의 정기 공휴일과 대체공휴일을 계산합니다. 미래의 법령 변경, 선거일, 임시공휴일은 자동 갱신되지 않습니다. 지역별 휴일은 포함하지 않습니다.

## Google 연결

1. 인증 파일이 이미 등록된 PC에서는 바로 **Google로 로그인**을 누르세요. 알림 영역의 달력 아이콘을 우클릭해 **Google 로그인 / 계정**을 선택할 수도 있습니다.
2. 3분 이내에 시스템 브라우저에서 Google 계정을 선택하고 [일정 조회 및 변경 권한](https://developers.google.com/workspace/calendar/api/auth?hl=ko)을 확인하세요. 승인하면 기본 캘린더의 일정을 읽고, 추가·수정·삭제할 수 있습니다. 시간이 지나면 위젯에서 **다시 로그인**을 누르세요.
3. 처음 설정하거나 인증을 초기화한 경우에만 Google Cloud의 **데스크톱 앱** 인증 JSON을 준비해 **인증 파일 불러오기**를 누르세요. OAuth 클라이언트 입력란에 Google 계정 이메일이나 비밀번호를 넣지 마세요. 401 오류가 지속되면 **인증 설정 → 인증 초기화**를 통해 다시 등록할 수 있습니다. 초기화하면 기존 로그인과 일정 캐시도 삭제됩니다.

본인 계정만 연결하려면 [Google 개인 모드](https://console.cloud.google.com/auth/overview/personal)에서 데스크톱 앱으로 등록하고 같은 프로젝트에서 [Google Calendar API](https://console.cloud.google.com/apis/library/calendar-json.googleapis.com)를 사용 설정하세요. 개인 모드는 만든 계정만 로그인할 수 있고 다른 모드로 바꿀 수 없습니다. 외부 앱 테스트의 7일 만료 규칙이 적용되지 않습니다. [Google의 모드별 안내](https://support.google.com/cloud/answer/15544987?hl=en)

## 일정을 쓰고 보관하는 방식

- 일정 편집창에서 [Google 캘린더의 11가지 일정 색상](https://developers.google.com/apps-script/reference/calendar/event-color) 중 하나를 선택하고 **저장**하세요. Google에서 지정한 색은 동기화 후 막대와 목록에 표시됩니다. **캘린더 기본색**은 Google에서 개별 색 지정이 해제되며 위젯에서는 파란색으로 표시됩니다.
- 날짜를 더블클릭하면 새 일정을 만들거나 그날의 전체 목록을 봅니다. 일정 막대를 더블클릭해 수정하고 **삭제 → 삭제 확인**으로 지웁니다. 반복 일정은 선택한 회차만 바뀝니다. 종일 일정은 마지막 날짜까지 포함합니다. 시간은 `09:30`, `09:30:15`, `09:30:15.125`처럼 입력할 수 있습니다.
- 로그인 중에는 5분마다, 월을 바꿀 때, 저장 직후에 동기화합니다. 상단 새로고침도 사용할 수 있습니다. 네트워크 오류 시 마지막으로 받아 둔 같은 계정·같은 달의 일정만 읽을 수 있습니다.
- 앱이 보관하는 인증 정보는 Windows 자격 증명 관리자에 저장됩니다. 원본 JSON은 앱이 삭제하지 않습니다. 안전하게 보관하고 저장소나 채팅에 올리지 마세요.
- 앱 데이터 폴더 `%APPDATA%\com.leeeecw.gcalwidget`의 `events.json`에는 현재 로그인 식별자와 마지막으로 본 달의 일정 제목·시간·메모 등이 평문으로 저장됩니다. `window.json`은 창 위치와 잠금 상태입니다. 계정 버튼에서 로그아웃하면 로컬 토큰과 일정 캐시를 지웁니다. **인증 초기화**는 클라이언트 정보도 지웁니다. 로그인 만료 또는 삭제 실패 시에는 민감한 값이 없는 `retirement.json`에 로그아웃 상태만 기록합니다. 다음 시작 때 이전 로그인을 복원하지 않고 삭제를 재시도합니다. Google 계정의 연결 권한을 철회하려면 [Google 계정 연결 관리](https://myaccount.google.com/connections)를 사용하세요.

## 개발과 검증

WSL Ubuntu에서 `npm ci`, `npm test`, `npm run build`를 차례로 실행합니다. `npm run dev`는 브라우저 미리보기입니다. 실제 인증과 창 제어는 Windows 앱에서 사용할 수 있습니다.

GitHub Actions의 `windows-latest`에서 Rust stable로 MSVC 디버그 빌드, Rust 테스트, Tauri 릴리스와 NSIS 설치 검사를 수행합니다. 작업 브랜치 또는 main으로 푸시하거나 Windows 워크플로를 수동 실행하면 됩니다. Google 인증 파일이나 저장소 시크릿은 필요 없습니다.

수동 Windows 빌드가 필요하다면 [Tauri 준비 사항](https://v2.tauri.app/start/prerequisites/)에 따라 Visual Studio Build Tools의 C++ 데스크톱 개발 도구, Rust MSVC, Node.js와 WebView2를 준비합니다. 루트에서 `npm ci`와 `npm run tauri -- build`를 실행하면 `src-tauri/target/release/`에 실행 파일, 하위 `bundle/nsis/`에 설치 파일이 생깁니다.

### 릴리스 및 자동 업데이트 설정

1. **Ed25519 서명 키 설정(최초 1회)**: `npx tauri signer generate`로 키 쌍을 생성하고, 공개 키는 `src-tauri/tauri.conf.json`의 `plugins.updater.pubkey`에 넣습니다. 개인 키는 GitHub 저장소 Secrets의 `TAURI_SIGNING_PRIVATE_KEY`(비밀번호 설정 시 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 포함)에 등록합니다.
2. **새 버전 배포**: `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`의 버전을 동일한 SemVer(`X.Y.Z`)로 올리고(의존성 변경 시 `src-tauri/Cargo.lock` 포함) 커밋한 뒤 태그를 푸시합니다. [Release 워크플로](https://github.com/Leeeecw/gcal-desktop-widget/actions/workflows/release.yml)가 서명된 NSIS 설치 파일과 `latest.json`을 GitHub Releases에 업로드합니다(수동 실행 시 `publish`를 끄면 초안으로 생성됩니다).

```bash
git tag vX.Y.Z && git push origin vX.Y.Z
```
