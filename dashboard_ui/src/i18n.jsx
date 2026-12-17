import React from "react";

// 웹 대시보드의 화면 언어. 장치 설정(config.json 의 ui_lang)과는 별개로 이 브라우저에만 저장된다.
export const LANG_KEY = "agentdeck.lang"; // 기존 저장값을 그대로 쓴다
export const LANGS = [
  { id: "ko", label: "한국어" },
  { id: "en", label: "English" },
];

const en = {
  "home.destination": "Destination",
  "home.parentTarget": "Parent ({name})",
  "home.firstFree": "First free slot",
  "home.move": "Move",
  "home.copy": "Duplicate",
  "home.destinationFull": "No free slots in this destination. Nothing changed.",
  "home.dragHint": "Drag keys to swap them. Drop on a folder, Up or the path above to move inside. Drag over a page number to switch pages. Hold Shift to swap with a folder instead.",
  "home.sectionTitle": "Home screen layout",
  "home.slotTitle": "Slot {n}",
  "home.empty": "Empty",
  "home.emptyOption": "Empty",
  "home.reservedShort": "Profile key",
  "home.reservedTitle": "This slot uses the profile key “{label}”.",
  "home.openFolder": "Open {name}",
  "home.function": "What this slot does",
  "home.folderName": "Folder name",
  "home.newFolder": "Or make a folder here",
  "home.folderPlaceholder": "e.g. Work",
  "home.look": "Appearance",
  "home.iconFromApp": "Use an app icon",
  "home.moveTitle": "Move or duplicate",
  "home.addPage": "Add page",
  "quick.desc": "Add a ready-made folder in one click. You can edit it afterwards.",
  "quick.contents": "{name} folder contents",
  "quick.removeApp": "Remove {name}",
  "quick.needApp": "Pick a media app below",
  "profiles.tabHome": "Home screen",
  "profiles.tabInputs": "Keys, buttons & knobs",
  "profiles.tabHomeDesc": "Arrange the shortcuts, apps and folders on keys 1–10 of the device's home screen. Add pages and folders for more.",
  "profiles.tabInputsDesc": "Give keys, physical buttons and knobs a fixed action for this profile. A key set here overrides its home screen shortcut.",

  "nav.status": "Status",
  "nav.profiles": "Profiles & inputs",
  "nav.settings": "Settings",
  "nav.language": "Language",
  "device.state": "{model} · {state}",
  "device.connectedLower": "connected",
  "device.disconnectedLower": "disconnected",
  "device.none": "No device state",
  "loading": "Loading",
  "retry": "Retry",
  "serverUnreachable": "Server unreachable",

  "status.title": "Status",
  "status.figures": "Device status",
  "status.device": "Device",
  "status.connected": "Connected",
  "status.disconnected": "Disconnected",
  "status.model": "Model",
  "status.activeProfile": "Active profile",
  "status.page": "Page",
  "status.serverRunning": "Server running",
  "status.serverError": "Server error",
  "status.waiting": "waiting for device state",

  "settings.title": "Settings",
  "settings.autoDetect": "Auto-detect only",
  "settings.onePerLine": "One per line",
  "settings.remove": "Remove",
  "settings.add": "Add",
  "settings.save": "Save",
  "settings.discard": "Discard",
  "settings.unsaved": "Unsaved changes",
  "settings.saved": "Saved",

  "profiles.title": "Profiles & inputs",
  "profiles.device": "Device",
  "profiles.activeOnDevice": "Active on device",
  "profiles.page": "Page",
  "profiles.connected": "Connected",
  "profiles.disconnected": "Disconnected",
  "profiles.list": "Profiles",
  "profiles.onDevice": "on device",
  "profiles.new": "New",
  "profiles.atLimit": "At most 5 active profiles",
  "profiles.rename": "Rename",
  "profiles.duplicate": "Duplicate",
  "profiles.makeActive": "Make active on device",
  "profiles.delete": "Delete",
  "profiles.renamePrompt": "Profile name",
  "profiles.displayKeys": "Display keys · profile {name}",
  "profiles.inputsFor": "Inputs for profile {name}",
  "profiles.buttons": "Buttons",
  "profiles.knobs": "Knobs",
  "profiles.d200xOnly": "Physical buttons and knobs are available on the D200X only",
  "profiles.none": "None",
  "profiles.pageDefault": "Page default",
  "profiles.nowShowing": "now showing {label} (page {page})",
  "profiles.onPage": "page {page}",
  "profiles.pageDefaultNote": "The device page decides what this key does, so it changes as you move between pages",
  "profiles.wideShort": "{n} · wide",
  "profiles.selectedInput": "Selected input",
  "profiles.scopeProfile": "This profile only",
  "profiles.saveApply": "Save / Apply",
  "profiles.discard": "Discard",
  "profiles.dirty": "Unsaved changes, not applied to the device yet",
  "profiles.saved": "Layout saved",
  "profiles.savedOffline": "Saved. The latest layout will sync when the device reconnects.",
  "profiles.savedInactive": "Saved. Switch to this profile to use it on the device.",
  "profiles.homeKeys": "Home page 1 and device controls · {name}",
  "profiles.restoreLimit": "5 profiles are already active, delete one before restoring",
  "profiles.trash": "Deleted profiles",
  "profiles.trashNote": "Keeps up to {max}. When full, deleting another removes the oldest.",
  "profiles.trashCount": "{n} of {max}",
  "profiles.empty": "Empty",
  "profiles.restore": "Restore",
  "profiles.deletePermanently": "Delete permanently",
  "profiles.number": "{slot} · number",
  "brand.tagline": "Deck control",
  "toast.close": "Dismiss",
  "status.subtitle": "Live view of your deck",
  "status.livePreview": "Live screen",
  "status.livePreviewNote": "What the deck is showing right now",
  "status.editKeys": "Edit key assignments",
  "status.profiles": "Profiles",
  "status.profilesCount": "{n} of {max} in use",
  "status.quick": "Shortcuts",
  "status.quickProfiles": "Assign actions to keys, buttons and knobs",
  "status.quickSettings": "Device, pages and data sources",
  "status.noScreen": "No screen yet. Connect the deck to see it here.",
  "settings.subtitle": "Stored in config.json. Nothing changes until you save.",
  "settings.search": "Search settings",
  "settings.noMatch": "No settings match “{q}”",
  "settings.changes": "{n} unsaved",
  "settings.savedToast": "Settings saved",
  "settings.sections": "Sections",
  "settings.on": "On",
  "settings.off": "Off",
  "profiles.subtitle": "Choose what each key, button and knob does",
  "profiles.renameAction": "Rename {name}",
  "profiles.renameHint": "Enter to save, Esc to cancel",
  "profiles.renamed": "Renamed to “{name}”",
  "profiles.nameEmpty": "A profile needs a name",
  "profiles.created": "Profile “{name}” created",
  "profiles.activated": "“{name}” is now active on the device",
  "profiles.deleted": "“{name}” moved to trash",
  "profiles.restored": "Profile restored",
  "profiles.purged": "Deleted permanently",
  "profiles.inspectorEmpty": "Pick a key, button or knob on the deck to assign it.",
  "profiles.dragHint": "Drag a key onto another to swap them",
  "profiles.dragHintHome": "Drag a shortcut onto a folder to move it inside. Other keys swap places.",
  "profiles.swapWith": "Swap with",
  "settings.homeLayoutHelp": "Rearrange by dragging keys on the Profiles & inputs page while the deck shows the home page.",
  "settings.resetDefault": "Reset to default",
  "home.root": "Home",
  "home.up": "Up",
  "home.home": "Home",
  "home.page_prev": "Previous page",
  "home.page_next": "Next page",
  "home.noExit": "Can't save. {name} page {page} has no path to Up or Home. Assign an exit on a screen key or an available hardware button or knob press.",
  "home.color": "Folder color",
  "home.icon": "Folder image",
  "home.resetIcon": "Reset icon",
  "home.folder": "Folder",
  "bin.title": "Folder trash",
  "bin.delete": "Move folder to trash",
  "bin.scope": "Deleting “{name}” removes {folders} subfolders and {buttons} buttons when saved.",
  "bin.original": "Original slot in {parent}, page {page}, key {slot}",
  "bin.alternate": "Original slot occupied. Restore to {parent}, page {page}, key {slot}?",
  "bin.rename": "“{name}” already exists. Enter a new name",
  "bin.full": "No empty slot in the original parent. Kept in trash.",
  "bin.parentMissing": "Original parent unavailable at this depth. Kept in trash.",
  "bin.empty": "Empty folder trash",
  "bin.emptyDraft": "Saving will permanently remove the emptied items.",
  "apps.pick": "Pick installed app",
  "apps.search": "Search apps by name",
  "apps.none": "No matching apps",
  "apps.repick": "Re-pick app",
  "apps.missing": "App not found",
  "apps.fallback": "Icon unavailable · Choose image",
  "apps.failed": "Could not load app or image",
  "home.moveInto": "Move into {name}",
  "home.copyInto": "Duplicate into {name}",
  "home.folderFull": "No empty slots in this folder. Nothing changed.",
  "home.folderDepth": "Folders can only be two levels deep.",
  "quick.title": "Quick setup",
  "quick.open": "Open existing folder",
  "quick.full": "Home is full. Saving will create Home page {page} for {name} in slot {slot}.",
  "quick.place": "Add {name} to Home page {page}, slot {slot}.",
  "quick.metrics": "memory · disk · network",
  "home.media_previous": "Previous track",
  "home.media_play_pause": "Play / pause",
  "home.media_next": "Next track",
  "home.duplicate": "A folder with this name already exists in this profile.",
  "home.assigned": "To edit this shortcut, set this key back to “Page default” on the Keys, buttons & knobs tab.",
  "home.editKey": "Change on the Keys tab",
  "home.summary": "Summary",
  "home.limits": "Limits",
  "home.agents": "Agents",
  "home.machines": "Machines",
  "home.stocks": "Stocks",

  "dialog.unsavedTitle": "Unsaved changes",
  "dialog.unsavedBody": "You have unsaved changes to profile {name}.",
  "dialog.save": "Save",
  "dialog.discard": "Discard",
  "dialog.cancel": "Cancel",
  "dialog.delete": "Delete",
  "dialog.deleteTitle": "Delete profile {name}?",
  "dialog.assigned": "Assigned to {slots}. Those inputs become “None”.",
  "dialog.trashFull": "The trash is full: the oldest trashed profile ({name}) will be permanently deleted.",
  "dialog.toTrash": "It moves to the trash and can be restored.",

  "slot.key": "Key {n}",
  "slot.keyWide": "Key {n} · wide display",
  "slot.button": "Button {n}",
  "slot.knob": "Knob {n}",
  "slot.knobPart": "Knob {n} · {part}",
  "part.left": "turn left",
  "part.right": "turn right",
  "part.press": "press",
  "part.rotate": "rotate",
  "partTitle.rotate": "Rotate",
  "rotate.hint": "Turn left lowers, turn right raises",
  "rotate.customShort": "Custom",
  "rotate.custom": "Custom (left: {left}, right: {right})",
  "rotate.both": "{label} (both directions)",
  "partTitle.left": "Turn left",
  "partTitle.right": "Turn right",
  "partTitle.press": "Press",

  "action.profileOption": "Switch to profile {name}",
  "action.profileChip": "Profile {name}",
  "action.withArg": "{label} {arg}",
  "model.notDetected": "Model not detected, assumed {model}",
  "model.isD200X": "My device is a D200X",
  "model.manual": "Model set manually to {model}",
  "model.useAuto": "Use auto-detect",
};

const ko = {
  "home.destination": "대상",
  "home.parentTarget": "상위 ({name})",
  "home.firstFree": "첫 번째 빈칸",
  "home.move": "이동",
  "home.copy": "복제",
  "home.destinationFull": "선택한 대상에 빈칸이 없습니다. 변경된 내용이 없습니다.",
  "home.dragHint": "칸을 끌어 자리를 바꿔요. 폴더·상위로·위쪽 경로에 놓으면 그 안으로 옮겨지고, 페이지 번호 위로 끌면 페이지가 넘어가요. 폴더와 자리만 바꾸려면 Shift를 누른 채 놓으세요.",
  "home.sectionTitle": "홈 화면 배치",
  "home.slotTitle": "{n}번 칸",
  "home.empty": "비어 있음",
  "home.emptyOption": "비워 두기",
  "home.reservedShort": "프로필 키",
  "home.reservedTitle": "이 칸은 프로필 키 “{label}”(으)로 지정되어 있어요.",
  "home.openFolder": "{name} 열기",
  "home.function": "이 칸의 기능",
  "home.folderName": "폴더 이름",
  "home.newFolder": "또는 여기에 폴더 만들기",
  "home.folderPlaceholder": "예: 업무",
  "home.look": "모양",
  "home.iconFromApp": "앱 아이콘 사용",
  "home.moveTitle": "옮기기 · 복제",
  "home.addPage": "페이지 추가",
  "quick.desc": "자주 쓰는 구성을 폴더로 한 번에 추가해요. 추가한 뒤에도 자유롭게 고칠 수 있어요.",
  "quick.contents": "{name} 폴더에 들어갈 기능",
  "quick.removeApp": "{name} 빼기",
  "quick.needApp": "아래에서 미디어 앱을 골라 주세요",
  "profiles.tabHome": "홈 화면",
  "profiles.tabInputs": "키 · 버튼 · 노브",
  "profiles.tabHomeDesc": "기기 홈 화면 1–10번 칸에 바로 가기·앱·폴더를 배치해요. 페이지와 폴더를 늘려 더 담을 수 있어요.",
  "profiles.tabInputsDesc": "키, 물리 버튼, 노브에 이 프로필에서 늘 쓰는 기능을 지정해요. 여기서 지정한 키는 홈 화면 바로 가기보다 우선해요.",

  "nav.status": "상태",
  "nav.profiles": "프로필 및 입력",
  "nav.settings": "설정",
  "nav.language": "화면 언어",
  "device.state": "{model} · {state}",
  "device.connectedLower": "연결됨",
  "device.disconnectedLower": "연결 끊김",
  "device.none": "기기 상태 없음",
  "loading": "불러오는 중",
  "retry": "다시 시도",
  "serverUnreachable": "서버에 연결할 수 없음",

  "status.title": "상태",
  "status.figures": "기기 상태",
  "status.device": "기기",
  "status.connected": "연결됨",
  "status.disconnected": "연결 끊김",
  "status.model": "모델",
  "status.activeProfile": "활성 프로필",
  "status.page": "페이지",
  "status.serverRunning": "서버 실행 중",
  "status.serverError": "서버 오류",
  "status.waiting": "기기 상태를 기다리는 중",

  "settings.title": "설정",
  "settings.autoDetect": "자동 감지만",
  "settings.onePerLine": "한 줄에 하나씩",
  "settings.remove": "삭제",
  "settings.add": "추가",
  "settings.save": "저장",
  "settings.discard": "되돌리기",
  "settings.unsaved": "저장하지 않은 변경 사항",
  "settings.saved": "저장됨",

  "profiles.title": "프로필 및 입력",
  "profiles.device": "기기",
  "profiles.activeOnDevice": "기기의 활성 프로필",
  "profiles.page": "페이지",
  "profiles.connected": "연결됨",
  "profiles.disconnected": "연결 끊김",
  "profiles.list": "프로필",
  "profiles.onDevice": "사용 중",
  "profiles.new": "새 프로필",
  "profiles.atLimit": "활성 프로필은 최대 5개",
  "profiles.rename": "이름 변경",
  "profiles.duplicate": "복제",
  "profiles.makeActive": "기기에 적용",
  "profiles.delete": "삭제",
  "profiles.renamePrompt": "프로필 이름",
  "profiles.displayKeys": "화면 키 · {name} 프로필",
  "profiles.inputsFor": "{name} 프로필의 입력",
  "profiles.buttons": "버튼",
  "profiles.knobs": "노브",
  "profiles.d200xOnly": "물리 버튼과 노브는 D200X에서만 쓸 수 있음",
  "profiles.none": "없음",
  "profiles.pageDefault": "페이지 기본 동작",
  "profiles.nowShowing": "지금 {label} 표시 중 ({page} 페이지)",
  "profiles.onPage": "{page} 페이지",
  "profiles.pageDefaultNote": "기기의 현재 페이지가 이 키의 동작을 정하므로 페이지를 넘기면 바뀜",
  "profiles.wideShort": "{n} · 와이드",
  "profiles.selectedInput": "선택한 입력",
  "profiles.scopeProfile": "이 프로필에만 적용",
  "profiles.saveApply": "저장 및 적용",
  "profiles.discard": "되돌리기",
  "profiles.dirty": "저장하지 않은 변경 사항, 아직 기기에 적용되지 않음",
  "profiles.saved": "배치를 저장했습니다.",
  "profiles.savedOffline": "저장했습니다. 기기를 다시 연결하면 최신 배치가 적용됩니다.",
  "profiles.savedInactive": "저장했습니다. 기기에서 이 프로필로 전환하면 적용됩니다.",
  "profiles.homeKeys": "홈 1페이지 및 기기 입력 · {name}",
  "profiles.restoreLimit": "활성 프로필이 이미 5개, 복원하려면 하나를 먼저 삭제",
  "profiles.trash": "삭제한 프로필",
  "profiles.trashNote": "최대 {max}개까지 보관해요. 가득 차면 새로 삭제할 때 가장 오래된 것부터 지워져요.",
  "profiles.trashCount": "{n} / {max}",
  "profiles.empty": "비어 있음",
  "profiles.restore": "복원",
  "profiles.deletePermanently": "영구 삭제",
  "profiles.number": "{slot} · 번호",
  "brand.tagline": "덱 컨트롤",
  "toast.close": "닫기",
  "status.subtitle": "덱의 지금 상태",
  "status.livePreview": "실시간 화면",
  "status.livePreviewNote": "덱이 지금 보여 주는 화면",
  "status.editKeys": "키 배정 편집",
  "status.profiles": "프로필",
  "status.profilesCount": "{max}개 중 {n}개 사용",
  "status.quick": "바로 가기",
  "status.quickProfiles": "키·버튼·노브에 기능 지정",
  "status.quickSettings": "기기, 페이지, 데이터 연결",
  "status.noScreen": "아직 화면이 없어요. 덱을 연결하면 여기에 보여요.",
  "settings.subtitle": "config.json 에 저장돼요. 저장을 누르기 전에는 바뀌지 않아요.",
  "settings.search": "설정 검색",
  "settings.noMatch": "“{q}”와 맞는 설정이 없어요",
  "settings.changes": "저장 안 된 변경 {n}개",
  "settings.savedToast": "설정을 저장했어요",
  "settings.sections": "섹션",
  "settings.on": "켬",
  "settings.off": "끔",
  "profiles.subtitle": "키·버튼·노브가 할 일을 정해요",
  "profiles.renameAction": "{name} 이름 바꾸기",
  "profiles.renameHint": "Enter 저장 · Esc 취소",
  "profiles.renamed": "이름을 “{name}”(으)로 바꿨어요",
  "profiles.nameEmpty": "프로필 이름을 입력하세요",
  "profiles.created": "“{name}” 프로필을 만들었어요",
  "profiles.activated": "“{name}”을(를) 기기에 적용했어요",
  "profiles.deleted": "“{name}”을(를) 휴지통으로 옮겼어요",
  "profiles.restored": "프로필을 복원했어요",
  "profiles.purged": "완전히 삭제했어요",
  "profiles.inspectorEmpty": "덱에서 키·버튼·노브를 골라 기능을 지정하세요.",
  "profiles.dragHint": "키를 다른 키 위로 끌어다 놓으면 자리가 바뀌어요",
  "profiles.dragHintHome": "바로 가기를 폴더 위로 끌면 폴더 안으로 이동해요. 다른 키는 자리가 바뀌어요.",
  "profiles.swapWith": "자리 바꾸기",
  "settings.homeLayoutHelp": "덱이 홈 화면일 때 '프로필 및 입력'에서 키를 드래그해서 바꿔요.",
  "settings.resetDefault": "기본값으로",
  "home.root": "홈",
  "home.up": "상위로",
  "home.home": "홈",
  "home.page_prev": "이전 페이지",
  "home.page_next": "다음 페이지",
  "home.noExit": "{name} {page}페이지에서 나갈 수 없어 저장할 수 없습니다. 화면 키나 사용 가능한 물리 버튼·노브 누름에 상위로 또는 홈을 지정하세요.",
  "home.color": "폴더 색상",
  "home.icon": "폴더 이미지",
  "home.resetIcon": "기본 아이콘",
  "home.folder": "폴더",
  "bin.title": "폴더 휴지통",
  "bin.delete": "폴더를 휴지통으로",
  "bin.scope": "‘{name}’ 삭제 시 저장하면 하위 폴더 {folders}개와 버튼 {buttons}개가 함께 삭제됩니다.",
  "bin.original": "원래 위치 · {parent} {page}페이지 {slot}번",
  "bin.alternate": "원래 자리가 사용 중입니다. {parent} {page}페이지 {slot}번에 복원할까요?",
  "bin.rename": "‘{name}’ 폴더가 이미 있습니다. 새 이름을 입력하세요",
  "bin.full": "원래 상위 위치에 빈칸이 없어 휴지통에 보관합니다.",
  "bin.parentMissing": "원래 상위 폴더를 이 깊이에서 찾을 수 없어 휴지통에 보관합니다.",
  "bin.empty": "폴더 휴지통 비우기",
  "bin.emptyDraft": "저장하면 비운 항목이 영구 삭제됩니다.",
  "apps.pick": "설치된 앱 선택",
  "apps.search": "앱 이름으로 찾기",
  "apps.none": "일치하는 앱이 없어요",
  "apps.repick": "앱 다시 선택",
  "apps.missing": "앱을 찾을 수 없음",
  "apps.fallback": "아이콘 추출 실패 · 이미지 선택",
  "apps.failed": "앱 또는 이미지를 불러올 수 없습니다",
  "home.moveInto": "{name} 폴더로 이동",
  "home.copyInto": "{name} 폴더에 복제",
  "home.folderFull": "폴더에 빈칸이 없습니다. 변경된 내용이 없습니다.",
  "home.folderDepth": "폴더는 두 단계까지만 만들 수 있습니다.",
  "quick.title": "빠른 설정",
  "quick.open": "기존 폴더 열기",
  "quick.full": "홈에 빈칸이 없어 저장하면 홈 {page}페이지를 새로 만들고 {slot}번에 {name} 폴더를 추가합니다.",
  "quick.place": "홈 {page}페이지 {slot}번에 {name} 폴더를 추가합니다.",
  "quick.metrics": "메모리 · 디스크 · 네트워크",
  "home.media_previous": "이전 곡",
  "home.media_play_pause": "재생/일시정지",
  "home.media_next": "다음 곡",
  "home.duplicate": "이 프로필에 같은 이름의 폴더가 있습니다.",
  "home.assigned": "이 바로 가기를 편집하려면 ‘키 · 버튼 · 노브’ 탭에서 이 키를 ‘페이지 기본 동작’으로 되돌리세요.",
  "home.editKey": "키 탭에서 바꾸기",
  "home.summary": "요약",
  "home.limits": "한도",
  "home.agents": "작업 현황",
  "home.machines": "머신",
  "home.stocks": "주식",

  "dialog.unsavedTitle": "저장하지 않은 변경 사항",
  "dialog.unsavedBody": "{name} 프로필에 저장하지 않은 변경 사항이 있습니다.",
  "dialog.save": "저장",
  "dialog.discard": "되돌리기",
  "dialog.cancel": "취소",
  "dialog.delete": "삭제",
  "dialog.deleteTitle": "{name} 프로필 삭제",
  "dialog.assigned": "{slots}에 지정되어 있습니다. 해당 입력은 “없음”으로 바뀝니다.",
  "dialog.trashFull": "휴지통이 가득 찼습니다. 가장 오래된 프로필({name})이 영구 삭제됩니다.",
  "dialog.toTrash": "휴지통으로 옮기며 나중에 복원할 수 있습니다.",

  "slot.key": "키 {n}",
  "slot.keyWide": "키 {n} · 와이드 화면",
  "slot.button": "버튼 {n}",
  "slot.knob": "노브 {n}",
  "slot.knobPart": "노브 {n} · {part}",
  "part.left": "왼쪽 회전",
  "part.right": "오른쪽 회전",
  "part.press": "누르기",
  "part.rotate": "회전",
  "partTitle.rotate": "회전",
  "rotate.hint": "왼쪽으로 돌리면 내림, 오른쪽으로 돌리면 올림",
  "rotate.customShort": "직접 지정",
  "rotate.custom": "직접 지정 (왼쪽: {left}, 오른쪽: {right})",
  "rotate.both": "{label} (양방향)",
  "partTitle.left": "왼쪽 회전",
  "partTitle.right": "오른쪽 회전",
  "partTitle.press": "누르기",

  "action.profileOption": "{name} 프로필로 전환",
  "action.profileChip": "프로필 {name}",
  "action.withArg": "{label} {arg}",
  "model.notDetected": "모델을 감지하지 못해 기본값 {model} 사용",
  "model.isD200X": "내 기기는 D200X",
  "model.manual": "모델 직접 설정: {model}",
  "model.useAuto": "자동 감지로 되돌리기",
};

// 서버가 영어로 보내는 이름들: 안정적인 id/경로로만 번역하고, 모르는 것은 서버 문구를 그대로 쓴다.
const ACTIONS_KO = {
  none: "없음",
  page: "페이지 이동",
  page_next: "다음 페이지",
  page_prev: "이전 페이지",
  up: "상위로",
  home: "홈",
  refresh: "지금 새로고침",
  device_brightness_up: "기기 밝기 올리기",
  device_brightness_down: "기기 밝기 내리기",
  profile: "프로필 전환",
  volume_up: "음량 올리기",
  volume_down: "음량 내리기",
  brightness_up: "화면 밝기 올리기",
  brightness_down: "화면 밝기 내리기",
  media_play_pause: "재생 / 일시정지",
  media_previous: "이전 트랙",
  media_next: "다음 트랙",
};
// 노브 회전 기능 이름 (방향 없이): 쌍의 공통 이름 → 라벨. 모르는 것은 서버 영어 라벨에서 방향 낱말을 뺀 것
const ROTATION = {
  en: { volume: "Volume", brightness: "Screen brightness", device_brightness: "Device brightness", media: "Track" },
  ko: { volume: "음량", brightness: "화면 밝기", device_brightness: "기기 밝기", media: "트랙 이동" },
};
// 인자가 붙은 기능의 짧은 이름 (칩·목록용)
const ACTION_ARG = {
  en: { page: "Go to page {arg}" },
  ko: { page: "{arg}페이지로 이동" },
};

const GROUPS_KO = {
  general: "일반",
  device: "기기",
  server: "서버",
  agents: "에이전트",
  machines: "머신",
  studio: "스튜디오",
  market: "증시",
  sound: "소리",
  extras: "기타",
};

const SETTINGS_EN = {
  ui_lang: "Device language",
  home_layout: "Home screen layout",
  "device.vid": "Device VID",
  "device.pid": "Device PID",
  "d200x_wire.phys_base": "D200X physical button base index",
  "d200x_wire.knob_base": "D200X knob base index",
  debug_input: "Log knob and button input",
  "dashboard_web.enabled": "Web dashboard",
  "dashboard_web.port": "Web dashboard port",
  "studio.host": "Studio host (empty or \"local\" = this Mac)",
};

const SETTINGS_KO = {
  ui_lang: "기기 화면 언어",
  home_layout: "홈 화면 배치",
  log_level: "로그 수준",
  screensaver_min: "화면 보호기 대기 시간(분)",
  screensaver_scene: "화면 보호기 장면",
  aquarium_fish: "수족관 물고기 수",
  device_brightness: "기기 밝기",
  device_model: "기기 모델",
  "device.vid": "기기 VID",
  "device.pid": "기기 PID",
  "device.interface": "기기 인터페이스 번호",
  "d200x_wire.phys_base": "D200X 물리 버튼 시작 번호",
  "d200x_wire.knob_base": "D200X 노브 시작 번호",
  debug_input: "노브·버튼 입력 기록",
  "dashboard_web.enabled": "웹 대시보드",
  "dashboard_web.port": "웹 대시보드 포트",
  agent_source: "에이전트 정보 출처",
  "hooks.hosts": "훅 호스트",
  machines: "머신",
  external_drives: "외장 드라이브",
  "studio.enabled": "스튜디오",
  "studio.host": "스튜디오 호스트 (비우거나 local = 이 Mac)",
  "studio.tower_space": "타워 스페이스",
  "studio.tower_main_tab": "타워 기본 탭",
  "studio.lead_pane": "리드 패널",
  "studio.worktree_globs": "워크트리 경로 패턴",
  "agy.enabled": "Agy",
  "agy.host": "Agy 호스트",
  "market.enabled": "증시",
  "market.portfolio": "보유 종목",
  "market.sectors": "관심 업종",
  "sound.enabled": "효과음",
  "sound.volume": "효과음 음량",
  "parcels.enabled": "택배 조회",
  "flow.enabled": "Flow",
  "higgsfield.enabled": "Higgsfield",
};

// object_list 안의 칸 이름 (부모 경로.칸)
const FIELDS_KO = {
  "machines.name": "이름",
  "machines.ssh": "SSH",
  "machines.mole": "Mole",
  "external_drives.volume": "볼륨",
  "external_drives.machine": "머신",
};
const FIELDS_EN = { "machines.ssh": "SSH" };

const OPTIONS = {
  en: { ui_lang: { auto: "Auto", ko: "한국어", en: "English" } },
  ko: {
    model_source: { auto: "자동 감지", manual: "수동 설정", default: "기본값" },
    ui_lang: { auto: "자동", ko: "한국어", en: "English" },
    screensaver_scene: { aqua: "수족관", fire: "모닥불", rain: "비", beach: "해변", alternate: "번갈아" },
  },
};

// 서버 오류 문구 → 한국어 (형태가 정해진 것만, 나머지는 원문 그대로)
const ERRORS_KO = [
  [/^action must be a non-empty string$/, () => "기능이 비어 있음"],
  [/^unknown action: (.+)$/, (m) => `알 수 없는 기능: ${m[1]}`],
  [/^(.+) is not a directional action \(knob rotation accepts only directional actions\)$/,
    (m) => `${m[1]}은(는) 노브 회전에 쓸 수 없음 (방향이 있는 기능만 가능)`],
  [/^unknown profile: (.+)$/, (m) => `알 수 없는 프로필: ${m[1]}`],
  [/^not a display button slot$/, () => "화면 키 입력이 아님"],
  [/^slot not available on (.+)$/, (m) => `${m[1]}에는 없는 입력`],
  [/^not a physical button \/ knob slot$/, () => "물리 버튼·노브 입력이 아님"],
  [/^no profile (.+)$/, (m) => `프로필 없음: ${m[1]}`],
  [/^no trashed profile (.+)$/, (m) => `휴지통에 없는 프로필: ${m[1]}`],
  [/^profile name is empty$/, () => "프로필 이름이 비어 있음"],
  [/^at most (\d+) active profiles; delete one first$/, (m) => `활성 프로필은 최대 ${m[1]}개, 하나를 먼저 삭제`],
  [/^at most (\d+) active profiles$/, (m) => `활성 프로필은 최대 ${m[1]}개`],
  [/^the last remaining profile cannot be deleted$/, () => "마지막 남은 프로필은 삭제할 수 없음"],
  [/^trash holds (\d+); confirm deleting the oldest$/, (m) => `휴지통은 ${m[1]}개까지, 가장 오래된 항목 삭제를 확인해야 함`],
  [/^must be true or false$/, () => "켬 또는 끔이어야 함"],
  [/^must be an integer$/, () => "정수여야 함"],
  [/^must be a number$/, () => "숫자여야 함"],
  [/^must be >= (.+)$/, (m) => `${m[1]} 이상이어야 함`],
  [/^must be <= (.+)$/, (m) => `${m[1]} 이하여야 함`],
  [/^must be text$/, () => "텍스트여야 함"],
  [/^must be text or empty$/, () => "텍스트이거나 비어 있어야 함"],
  [/^must be one of (.+)$/, (m) => `다음 중 하나여야 함: ${m[1]}`],
  [/^must be empty or one of (.+)$/, (m) => `비어 있거나 다음 중 하나여야 함: ${m[1]}`],
  [/^must be a list of text$/, () => "텍스트 목록이어야 함"],
  [/^must be a list of ssh targets \(null = this Mac\)$/, () => "SSH 대상 목록이어야 함 (빈 줄 = 이 Mac)"],
  [/^must be a list$/, () => "목록이어야 함"],
  [/^item (\d+) must be an object$/, (m) => `${m[1]}번째 항목 형식이 잘못됨`],
  [/^item (\d+) (\S+): required$/, (m) => `${m[1]}번째 항목 ${m[2]}: 필수`],
  [/^item (\d+) (\S+): (.+)$/, (m) => `${m[1]}번째 항목 ${m[2]}: ${translateError(m[3], "ko")}`],
  [/^unknown setting$/, () => "알 수 없는 설정"],
  [/^not found$/, () => "찾을 수 없음"],
  [/^invalid$/, () => "값이 올바르지 않음"],
  [/^could not write config: (.+)$/, (m) => `설정 파일을 쓸 수 없음: ${m[1]}`],
];

function translateError(msg, lang) {
  if (lang !== "ko" || typeof msg !== "string") return msg;
  for (const [re, fn] of ERRORS_KO) {
    const m = msg.match(re);
    if (m) return fn(m);
  }
  return msg;
}

const fill = (s, vars) => (vars ? s.replace(/\{(\w+)\}/g, (_, k) => (k in vars ? String(vars[k]) : `{${k}}`)) : s);

// "screensaver_min" -> "Screensaver min"
export const readable = (key) => {
  const s = String(key).replace(/[._]+/g, " ").trim();
  return s.charAt(0).toUpperCase() + s.slice(1);
};

function makeT(lang) {
  const dict = lang === "ko" ? ko : en;
  const t = (key, vars) => fill(dict[key] ?? en[key] ?? key, vars);
  t.lang = lang;
  t.action = (id, fallback) => (lang === "ko" && ACTIONS_KO[id]) || fallback;
  t.actionWithArg = (id, label, arg) => {
    const tpl = ACTION_ARG[lang][id];
    return tpl ? fill(tpl, { arg }) : fill(dict["action.withArg"], { label, arg });
  };
  t.rotation = (id, fallback) => ROTATION[lang][id] || fallback;
  t.group = (g) => (lang === "ko" && GROUPS_KO[g]) || readable(g);
  t.setting = (path) => (lang === "ko" ? SETTINGS_KO[path] : SETTINGS_EN[path]) || readable(path);
  t.field = (parent, f) => (lang === "ko" ? FIELDS_KO[`${parent}.${f}`] : FIELDS_EN[`${parent}.${f}`]) || readable(f);
  t.option = (path, o) => OPTIONS[lang][path]?.[o] ?? String(o);
  t.error = (msg) => translateError(msg, lang);
  return t;
}

function initialLang() {
  try {
    const v = window.localStorage.getItem(LANG_KEY);
    if (v === "ko" || v === "en") return v;
  } catch {
    // 저장소를 쓸 수 없으면 브라우저 언어로
  }
  const nav = (typeof navigator !== "undefined" && navigator.language) || "";
  return nav.toLowerCase().startsWith("ko") ? "ko" : "en";
}

const LangContext = React.createContext({ lang: "en", setLang: () => {}, t: makeT("en") });

export function LangProvider({ children }) {
  const [lang, setLangState] = React.useState(initialLang);
  const t = React.useMemo(() => makeT(lang), [lang]);
  React.useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  const setLang = React.useCallback((v) => {
    setLangState(v);
    try {
      window.localStorage.setItem(LANG_KEY, v);
    } catch {
      // 저장하지 못해도 이번 화면에서는 바뀐다
    }
  }, []);
  const value = React.useMemo(() => ({ lang, setLang, t }), [lang, setLang, t]);
  return <LangContext.Provider value={value}>{children}</LangContext.Provider>;
}

export const useLang = () => React.useContext(LangContext);
export const useT = () => React.useContext(LangContext).t;

export function LangSwitch() {
  const { lang, setLang, t } = useLang();
  return (
    <div className="lang-switch" role="group" aria-label={t("nav.language")}>
      {LANGS.map((l) => (
        <button key={l.id} type="button" lang={l.id} aria-pressed={lang === l.id}
                className={lang === l.id ? "is-selected" : ""} onClick={() => setLang(l.id)}>
          {l.label}
        </button>
      ))}
    </div>
  );
}
