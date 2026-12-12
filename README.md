# 월간 캘린더

Windows 10·11 x64용 Google 캘린더 위젯입니다. 기본 캘린더 하나를 표시합니다. 일정은 PC의 현지 시간으로 보입니다.

## 실행하기

- 설치하려면 `windows-installer` 압축 안의 `*-setup.exe`를 실행하세요. 설치 없이 쓰려면 `windows-exe` 안의 `gcal-desktop-widget.exe`만 원하는 폴더에 두고 실행하세요. 두 파일 중 하나만 선택하세요.
- [GitHub Actions의 Windows 작업](https://github.com/Leeeecw/gcal-desktop-widget/actions/workflows/windows-build.yml)에서 최신 소스와 일치하는 성공한 빌드를 선택하고 **Artifacts**에서 받습니다. 개인용 서명 없는 빌드입니다. WebView2 런타임이 필요합니다.
- 프로그램은 바탕화면 뒤쪽에 머물며 작업 표시줄에는 보이지 않습니다. 알림 영역에서 흑백 달력 아이콘을 클릭하거나 우클릭해 **표시/복구**를 선택하세요. Win + D 이후에도 같은 방법으로 복구할 수 있습니다. 자동 복구는 Windows 버전에 따라 다를 수 있습니다.
- 상단의 빈 곳이나 월 제목으로 이동하고 가장자리 또는 모서리를 끌어 크기를 바꿉니다. 자물쇠를 누르면 둘 다 잠깁니다. 자동 실행과 종료는 트레이 메뉴에 있습니다.

## Google 연결

1. [Google Cloud 콘솔](https://console.cloud.google.com/)에서 개인용 프로젝트를 만들고 [Google Calendar API](https://console.cloud.google.com/apis/library/calendar-json.googleapis.com)를 사용 설정하세요.
2. Google Auth Platform에서 브랜딩과 연락처를 설정하고 **대상(Audience)**을 확인합니다. 외부 앱 테스트 상태라면 본인 이메일을 테스트 사용자로 추가하세요. 데이터 액세스에서 이 앱이 쓰는 범위는 `https://www.googleapis.com/auth/calendar.events`입니다.
3. [클라이언트](https://console.cloud.google.com/auth/clients)에서 **클라이언트 만들기 → 데스크톱 앱**을 선택하고 이름을 입력한 후 JSON을 다운로드하세요. 웹 애플리케이션용 JSON은 사용할 수 없습니다. [공식 설정 절차](https://developers.google.com/workspace/calendar/api/quickstart/python)
4. 위젯의 **인증 파일 불러오기**에서 그 파일을 선택하거나 ID와 클라이언트 보안 비밀번호를 직접 입력합니다. **Google 계정으로 로그인**을 누르고 시스템 브라우저에서 본인 계정과 요청 권한을 확인하세요. 로그인은 3분 안에 끝내야 합니다. 브라우저에 완료 안내가 나오면 창을 닫습니다.
5. 외부 앱이 테스트 상태이면 캘린더 권한의 갱신 토큰이 [7일 후 만료될 수 있습니다](https://developers.google.com/identity/protocols/oauth2#expiration). 본인이 관리하는 프로젝트에 적합하다면 **대상 → 앱 게시(Publish app)**로 프로덕션 상태를 선택한 뒤 재로그인하세요. 변경하면 프로젝트의 사용 대상이 넓어지며 경우에 따라 검증이 필요합니다. [Google 게시 상태 안내](https://support.google.com/cloud/answer/15549945). 확인되지 않은 앱 경고가 뜨면 본인이 만든 클라이언트인지와 권한을 먼저 확인하세요. 본인 프로젝트인 경우에만 화면에 표시된 고급 옵션에서 계속할 수 있습니다. 조직 정책이 차단한다면 관리자에게 문의하세요.

## 일정을 쓰고 보관하는 방식

- 날짜를 누르면 새 일정을 만들거나 그날의 전체 목록을 봅니다. 일정 막대를 눌러 수정하고 **삭제 → 삭제 확인**으로 지웁니다. 반복 일정은 선택한 회차만 바뀝니다. 종일 일정은 마지막 날짜까지 포함합니다. 시간은 `09:30`, `09:30:15`, `09:30:15.125`처럼 입력할 수 있습니다.
- 로그인 중에는 5분마다, 월을 바꿀 때, 저장 직후에 동기화합니다. 상단 새로고침도 사용할 수 있습니다. 네트워크 오류 시 마지막으로 받아 둔 같은 계정·같은 달의 일정만 읽을 수 있습니다.
- 앱이 보관하는 인증 정보는 Windows 자격 증명 관리자에 저장됩니다. 원본 JSON은 앱이 삭제하지 않습니다. 안전하게 보관하고 저장소나 채팅에 올리지 마세요.
- 앱 데이터 폴더 `%APPDATA%\com.leeeecw.gcalwidget`의 `events.json`에는 현재 로그인 식별자와 마지막으로 본 달의 일정 제목·시간·메모 등이 평문으로 저장됩니다. `window.json`은 창 위치와 잠금 상태입니다. 계정 버튼에서 로그아웃하면 로컬 토큰과 일정 캐시를 지웁니다. **인증 초기화**는 클라이언트 정보도 지웁니다. 로그인 만료 또는 삭제 실패 시에는 민감한 값이 없는 `retirement.json`에 로그아웃 상태만 기록합니다. 다음 시작 때 이전 로그인을 복원하지 않고 삭제를 재시도합니다. Google 계정의 연결 권한을 철회하려면 [Google 계정 연결 관리](https://myaccount.google.com/connections)를 사용하세요.

## 개발과 검증

WSL Ubuntu에서 `npm ci`, `npm test`, `npm run build`를 차례로 실행합니다. `npm run dev`는 브라우저 미리보기입니다. 실제 인증과 창 제어는 Windows 앱에서 사용할 수 있습니다.

GitHub Actions의 `windows-latest`에서 Rust stable로 MSVC 디버그 빌드, Rust 테스트, Tauri 릴리스와 NSIS 설치 검사를 수행합니다. 작업 브랜치 또는 main으로 푸시하거나 Windows 워크플로를 수동 실행하면 됩니다. Google 인증 파일이나 저장소 시크릿은 필요 없습니다.

수동 Windows 빌드가 필요하다면 [Tauri 준비 사항](https://v2.tauri.app/start/prerequisites/)에 따라 Visual Studio Build Tools의 C++ 데스크톱 개발 도구, Rust MSVC, Node.js와 WebView2를 준비합니다. 루트에서 `npm ci`와 `npm run tauri -- build`를 실행하면 `src-tauri/target/release/`에 실행 파일, 하위 `bundle/nsis/`에 설치 파일이 생깁니다.
