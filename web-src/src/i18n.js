// UI text in Korean and Simplified Chinese. The phone's language picks one;
// the menu (and the login screen) can switch it, remembered per device.
const L = {
  ko: {
    dow: ['일', '월', '화', '수', '목', '금', '토'],
    'meal.breakfast': '아침', 'meal.lunch': '점심', 'meal.dinner': '저녁', 'meal.snack': '간식',
    'rx.cheer': '잘했어', 'rx.brag': '메뉴 자랑', 'rx.hungry': '배고파', 'rx.date': '같이 먹자', 'rx.over': '초과 경고', 'rx.poke': '콕 찌르기',
    'rx.fromMe': '내가', 'rx.fromName': '{name}이(가)', 'rx.toMe': '나에게', 'rx.toName': '{name}에게', 'rx.line': "{from} {to} '{label}'",
    'rx.sent': "{name}에게 '{label}' 보냈어요", 'rx.fail': '보내지 못했어요',
    carb: '탄수', protein: '단백', fat: '지방', carb1: '탄', protein1: '단', fat1: '지',
    kcalLabel: '칼로리(kcal)', notEntered: '입력 전', uploading: '올리는 중…', loading: '불러오는 중…',
    empty: '아직 먹은 게 없어요', emptyHint: '아래 + 를 눌러 첫 끼를 찍어 보세요',
    'nav.mine': '나의 기록', 'nav.add': '기록하기', 'nav.friend': '친구', menu: '메뉴',
    'cap.title': '찍으면 스티커가 돼요', 'cap.forFriend': '{name}의 식사 기록', close: '닫기', shoot: '찍기', album: '앨범',
    'cap.nocam': '카메라를 쓸 수 없어요', 'cap.nocamHint': '오른쪽 아래 앨범에서 골라 주세요', 'cap.notReady': '카메라가 아직 준비 중이에요',
    'cap.badPhoto': '이 사진은 열 수 없어요', 'cap.cutting': '스티커로 오리는 중…', 'cap.cuttingBtn': '오리는 중…',
    'cap.name': '무엇을 먹었나요? (예: 김치찌개)', 'cap.note': '한 줄 메모 (스티커 옆에 붙어요)', 'cap.retake': '다시 찍기',
    'cap.server': '서버에서 오릴게요', 'cap.stick': '붙이기',
    whose: '{name}의 ', back: '뒤로', more: '더보기', noName: '이름을 적어 주세요', edit: '고치기',
    delConfirm: '이 식사를 지울까요? 되돌릴 수 없어요.', delete: '삭제', foodName: '음식 이름', note: '한 줄 메모',
    saveFail: '저장하지 못했어요', editTitle: '음식 고치기', addFood: '+ 음식 추가', save: '저장',
    together: '함께', noFriend: '아직 묶인 친구가 없어요', noFriendHint: 'NAS에서 calmate pair 를 실행하면 묶여요',
    setGoal: '목표 설정', me: '나', friendMeals: '{name}의 식사', reactLog: '반응 기록',
    noRecord: '아직 기록이 없어요', noRecordHint: '콕 찔러서 알려 줄까요?', noReact: '아직 반응이 없어요', noReactHint: '그날 주고받은 반응만 보여요',
    recordFor: '+ {name} 대신 기록하기',
    name: '이름', password: '비밀번호', loginFail: '이름이나 비밀번호가 달라요', noServer: '서버에 연결할 수 없어요',
    tagline: '둘이 같이 먹고, 같이 조절해요', start: '시작하기',
    goalRange: '1~10000 사이로 입력해 주세요', goalTitle: '하루 목표 칼로리', goalHint: '친구 목표도 같이 정할 수 있어요', meSuffix: ' (나)',
    withFriend: '{name} 님과 함께해요', goalMenu: '목표 칼로리 설정', logout: '로그아웃',
  },
  zh: {
    dow: ['日', '一', '二', '三', '四', '五', '六'],
    'meal.breakfast': '早餐', 'meal.lunch': '午餐', 'meal.dinner': '晚餐', 'meal.snack': '加餐',
    'rx.cheer': '真棒', 'rx.brag': '晒一晒', 'rx.hungry': '饿了', 'rx.date': '一起吃', 'rx.over': '超标了', 'rx.poke': '戳一戳',
    'rx.fromMe': '我', 'rx.fromName': '{name}', 'rx.toMe': '我', 'rx.toName': '{name}', 'rx.line': '{from}给{to}发了「{label}」',
    'rx.sent': '已向{name}发送「{label}」', 'rx.fail': '发送失败',
    carb: '碳水', protein: '蛋白质', fat: '脂肪', carb1: '碳', protein1: '蛋', fat1: '脂',
    kcalLabel: '热量(kcal)', notEntered: '未填写', uploading: '上传中…', loading: '加载中…',
    empty: '今天还没吃东西哦', emptyHint: '点下方 + 拍下第一餐吧',
    'nav.mine': '我的记录', 'nav.add': '记录', 'nav.friend': '好友', menu: '菜单',
    'cap.title': '拍一下，就变成贴纸', 'cap.forFriend': '帮{name}记录', close: '关闭', shoot: '拍照', album: '相册',
    'cap.nocam': '无法使用相机', 'cap.nocamHint': '请从右下角相册中选择', 'cap.notReady': '相机还在准备中',
    'cap.badPhoto': '无法打开这张照片', 'cap.cutting': '正在做成贴纸…', 'cap.cuttingBtn': '抠图中…',
    'cap.name': '吃了什么？（例：番茄炒蛋）', 'cap.note': '写一句小记（会贴在贴纸旁）', 'cap.retake': '重拍',
    'cap.server': '交给服务器来抠图', 'cap.stick': '贴上',
    whose: '{name}的', back: '返回', more: '更多', noName: '写下名字吧', edit: '修改',
    delConfirm: '要删除这一餐吗？删除后无法恢复。', delete: '删除', foodName: '食物名称', note: '一句小记',
    saveFail: '保存失败', editTitle: '修改食物', addFood: '+ 添加食物', save: '保存',
    together: '一起', noFriend: '还没有绑定好友', noFriendHint: '在 NAS 上运行 calmate pair 即可绑定',
    setGoal: '目标设置', me: '我', friendMeals: '{name}的饮食', reactLog: '互动记录',
    noRecord: '还没有记录', noRecordHint: '戳一戳提醒一下？', noReact: '还没有互动', noReactHint: '只显示当天的互动',
    recordFor: '+ 帮{name}记录',
    name: '名字', password: '密码', loginFail: '名字或密码不对', noServer: '无法连接服务器',
    tagline: '两个人一起吃，一起控制', start: '开始',
    goalRange: '请输入 1~10000 之间的数字', goalTitle: '每日目标热量', goalHint: '也可以帮好友设定目标', meSuffix: '（我）',
    withFriend: '正在和{name}一起', goalMenu: '设置目标热量', logout: '退出登录',
  },
};

export const LANGS = [['ko', '한국어'], ['zh', '中文']];

export let lang = localStorage.getItem('lang') || ((navigator.language || '').toLowerCase().startsWith('zh') ? 'zh' : 'ko');
document.documentElement.lang = lang;

export function setLang(l) {
  lang = l;
  localStorage.setItem('lang', l);
  document.documentElement.lang = l;
}

/** t('key', {name}) → text in the current language (falls back to Korean). */
export function t(key, vars) {
  const s = L[lang][key] ?? L.ko[key] ?? key;
  return vars && typeof s === 'string' ? s.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '') : s;
}
