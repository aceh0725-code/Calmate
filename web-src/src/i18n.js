// UI text in Korean and Simplified Chinese. The phone's language picks one;
// the menu (and the login screen) can switch it, remembered per device.
const L = {
  ko: {
    dow: ['일', '월', '화', '수', '목', '금', '토'],
    'meal.breakfast': '아침', 'meal.lunch': '점심', 'meal.dinner': '저녁', 'meal.snack': '간식',
    'rx.cheer': '잘했어', 'rx.brag': '메뉴 자랑', 'rx.hungry': '배고파', 'rx.date': '같이 먹자', 'rx.over': '초과 경고', 'rx.poke': '콕 찌르기',
    'rx.fromMe': '내가', 'rx.fromName': '{name}이(가)', 'rx.toMe': '나에게', 'rx.toName': '{name}에게', 'rx.line': "{from} {to} '{label}'",
    'rx.sent': "{name}에게 '{label}' 보냈어요", 'rx.fail': '보내지 못했어요',
    carb: '탄수', protein: '단백', fat: '지방', fiber: '식이섬유', sugar: '당류', sodium: '나트륨',
    water: '물', weight: '체중', 'weight.add': '+ 체중 기록', 'weight.title': '오늘 체중', 'weight.hint': '0을 넣으면 지워져요',
    'hist.title': '기록', 'hist.month': '{y}년 {m}월', 'hist.avg': '하루 평균', 'hist.days': '기록한 날', 'hist.over': '초과한 날', 'hist.dayUnit': '일',
    'hist.week': '이번 주 칼로리', 'hist.weight': '이번 달 체중', 'hist.noWeight': '홈 화면에서 체중을 기록하면 그래프가 생겨요', carb1: '탄', protein1: '단', fat1: '지',
    kcalLabel: '칼로리(kcal)', notEntered: '입력 전', uploading: '올리는 중…', loading: '불러오는 중…',
    empty: '아직 먹은 게 없어요', emptyHint: '아래 + 를 눌러 첫 끼를 찍어 보세요',
    'nav.mine': '나의 기록', 'nav.add': '기록하기', 'nav.friend': '친구', menu: '메뉴',
    'cap.title': '찍으면 스티커가 돼요', 'cap.forFriend': '{name}의 식사 기록', close: '닫기', shoot: '찍기', album: '앨범',
    'cap.nocam': '카메라를 쓸 수 없어요', 'cap.nocamHint': '오른쪽 아래 앨범에서 골라 주세요', 'cap.notReady': '카메라가 아직 준비 중이에요',
    'cap.badPhoto': '이 사진은 열 수 없어요', 'cap.cutting': '스티커로 오리는 중…', 'cap.shaping': '모양 다듬는 중…', 'cap.almost': '거의 다 됐어요…', 'cap.cuttingBtn': '오리는 중…',
    'cap.name': '무엇을 먹었나요? (예: 김치찌개)', 'cap.note': '한 줄 메모 (스티커 옆에 붙어요)', 'cap.retake': '다시 찍기',
    'cap.server': '서버에서 오릴게요', copy: '하나 더 먹었어요 (복사)', delAgain: '한 번 더 누르면 지워져요', 'cap.takenOn': '찍은 날짜에 맞춰 {m}월 {d}일에 기록해요', 'cap.stick': '붙이기',
    whose: '{name}의 ', back: '뒤로', more: '더보기', noName: '이름을 적어 주세요', edit: '고치기',
    delConfirm: '이 식사를 지울까요? 되돌릴 수 없어요.', delete: '삭제', foodName: '음식 이름', note: '한 줄 메모',
    saveFail: '저장하지 못했어요', editTitle: '음식 고치기', addFood: '+ 음식 추가', save: '저장',
    together: '함께', noFriend: '아직 친구가 없어요', noFriendHint: '초대 코드를 주고받으면 함께할 수 있어요', someone: '누군가',
    setGoal: '목표 설정', me: '나', friendMeals: '{name}의 식사', reactLog: '반응 기록',
    noRecord: '아직 기록이 없어요', noRecordHint: '콕 찔러서 알려 줄까요?', noReact: '아직 반응이 없어요', noReactHint: '그날 주고받은 반응만 보여요',
    recordFor: '+ {name} 대신 기록하기',
    loginId: '아이디', password: '비밀번호', loginFail: '아이디나 비밀번호가 달라요', noServer: '서버에 연결할 수 없어요',
    tagline: '친구와 같이 먹고, 같이 조절해요', start: '시작하기',
    nickname: '닉네임 (친구에게 보이는 이름)', signup: '가입하기', newHere: '처음이에요? 가입하기', haveAccount: '계정이 있어요? 로그인',
    forgot: '아이디나 비밀번호를 잊었다면 관리자에게 문의해 주세요',
    'su.badId': '아이디는 영문 소문자·숫자·_ 3~20자예요', 'su.badNick': '닉네임은 1~20자예요', 'su.shortPw': '비밀번호는 8자 이상이에요', 'su.taken': '이미 있는 아이디예요',
    'fr.title': '친구 추가', 'fr.intro': '친구와 연결하면 서로의 식단을 보고, 대신 기록하고, 응원할 수 있어요',
    'fr.myCode': '내 초대 코드', 'fr.copy': '복사', 'fr.copied': '초대 코드를 복사했어요', 'fr.share': '공유', 'fr.shareText': 'calmate에서 같이 해요! 내 초대 코드: {code}',
    'fr.input': '친구의 초대 코드 입력', 'fr.send': '친구 요청 보내기', 'fr.sent': '요청을 보냈어요. 친구가 수락하면 연결돼요', 'fr.nowFriends': '{name}님과 친구가 됐어요', 'fr.became': '친구가 됐어요',
    'fr.noCode': '없는 코드예요', 'fr.own': '내 코드예요', 'fr.already': '이미 친구이거나 요청을 보냈어요', 'fr.fail': '처리하지 못했어요',
    'fr.incoming': '받은 요청', 'fr.outgoing': '보낸 요청', 'fr.list': '내 친구', 'fr.none': '아직 친구가 없어요', 'fr.add': '친구 추가',
    'fr.accept': '수락', 'fr.decline': '거절', 'fr.cancel': '취소', 'fr.waiting': '수락 기다리는 중', 'fr.unfriend': '끊기',
    'fr.unfriendConfirm': '{name}님과 연결을 끊을까요? 서로의 기록을 더 볼 수 없어요.',
    'push.row': '알림 받기', 'push.on': '켜짐', 'push.off': '꺼짐', 'push.denied': '브라우저 설정에서 알림이 막혀 있어요',
    'push.ios': '아이폰은 홈 화면에 추가한 앱에서만 알림을 켤 수 있어요', 'push.unsupported': '이 브라우저는 알림을 지원하지 않아요', 'push.fail': '알림을 켜지 못했어요',
    'bgm.row': '배경음악', 'sfx.row': '효과음',
    'inst.title': '홈 화면에 Calmate 설치', 'inst.iosTitle': '아이폰 홈 화면에 Calmate 추가', 'inst.body': '앱처럼 바로 열리고, 친구 알림도 받을 수 있어요',
    'inst.go': '설치하기', 'inst.later': '나중에', 'inst.ok': '알겠어요', 'inst.menu': '앱으로 설치',
    'inst.ios1': 'Safari 아래(또는 위)의 공유 버튼을 눌러요', 'inst.ios2': "'홈 화면에 추가'를 눌러요", 'inst.ios3': '홈 화면의 Calmate로 열면 알림도 켤 수 있어요',
    'inst.manual': "브라우저 메뉴(⋮)에서 '앱 설치' 또는 '홈 화면에 추가'를 눌러 주세요",
    goalRange: '1~10000 사이로 입력해 주세요', goalTitle: '하루 목표 칼로리', goalHint: '친구 목표도 같이 정할 수 있어요', meSuffix: ' (나)',
    withFriends: '친구 {n}명과 함께해요', goalMenu: '목표 칼로리 설정', friendsMenu: '친구 관리', logout: '로그아웃',
  },
  zh: {
    dow: ['日', '一', '二', '三', '四', '五', '六'],
    'meal.breakfast': '早餐', 'meal.lunch': '午餐', 'meal.dinner': '晚餐', 'meal.snack': '加餐',
    'rx.cheer': '真棒', 'rx.brag': '晒一晒', 'rx.hungry': '饿了', 'rx.date': '一起吃', 'rx.over': '超标了', 'rx.poke': '戳一戳',
    'rx.fromMe': '我', 'rx.fromName': '{name}', 'rx.toMe': '我', 'rx.toName': '{name}', 'rx.line': '{from}给{to}发了「{label}」',
    'rx.sent': '已向{name}发送「{label}」', 'rx.fail': '发送失败',
    carb: '碳水', protein: '蛋白质', fat: '脂肪', fiber: '膳食纤维', sugar: '糖', sodium: '钠',
    water: '喝水', weight: '体重', 'weight.add': '+ 记录体重', 'weight.title': '今日体重', 'weight.hint': '填 0 可清除',
    'hist.title': '记录', 'hist.month': '{y}年{m}月', 'hist.avg': '日均', 'hist.days': '记录天数', 'hist.over': '超标天数', 'hist.dayUnit': '天',
    'hist.week': '本周热量', 'hist.weight': '本月体重', 'hist.noWeight': '在首页记录体重后，这里会出现曲线', carb1: '碳', protein1: '蛋', fat1: '脂',
    kcalLabel: '热量(kcal)', notEntered: '未填写', uploading: '上传中…', loading: '加载中…',
    empty: '今天还没吃东西哦', emptyHint: '点下方 + 拍下第一餐吧',
    'nav.mine': '我的记录', 'nav.add': '记录', 'nav.friend': '好友', menu: '菜单',
    'cap.title': '拍一下，就变成贴纸', 'cap.forFriend': '帮{name}记录', close: '关闭', shoot: '拍照', album: '相册',
    'cap.nocam': '无法使用相机', 'cap.nocamHint': '请从右下角相册中选择', 'cap.notReady': '相机还在准备中',
    'cap.badPhoto': '无法打开这张照片', 'cap.cutting': '正在做成贴纸…', 'cap.shaping': '正在修整形状…', 'cap.almost': '马上就好…', 'cap.cuttingBtn': '抠图中…',
    'cap.name': '吃了什么？（例：番茄炒蛋）', 'cap.note': '写一句小记（会贴在贴纸旁）', 'cap.retake': '重拍',
    'cap.server': '交给服务器来抠图', copy: '再吃一份（复制）', delAgain: '再点一次就删除', 'cap.takenOn': '按拍摄日期记到{m}月{d}日', 'cap.stick': '贴上',
    whose: '{name}的', back: '返回', more: '更多', noName: '写下名字吧', edit: '修改',
    delConfirm: '要删除这一餐吗？删除后无法恢复。', delete: '删除', foodName: '食物名称', note: '一句小记',
    saveFail: '保存失败', editTitle: '修改食物', addFood: '+ 添加食物', save: '保存',
    together: '一起', noFriend: '还没有好友', noFriendHint: '互换邀请码就能一起记录', someone: '有人',
    setGoal: '目标设置', me: '我', friendMeals: '{name}的饮食', reactLog: '互动记录',
    noRecord: '还没有记录', noRecordHint: '戳一戳提醒一下？', noReact: '还没有互动', noReactHint: '只显示当天的互动',
    recordFor: '+ 帮{name}记录',
    loginId: '账号', password: '密码', loginFail: '账号或密码不对', noServer: '无法连接服务器',
    tagline: '和好友一起吃，一起控制', start: '开始',
    nickname: '昵称（好友看到的名字）', signup: '注册', newHere: '第一次来？注册', haveAccount: '已有账号？登录',
    forgot: '忘记账号或密码，请联系管理员',
    'su.badId': '账号为 3~20 位小写字母、数字或 _', 'su.badNick': '昵称为 1~20 个字', 'su.shortPw': '密码至少 8 位', 'su.taken': '这个账号已被使用',
    'fr.title': '添加好友', 'fr.intro': '和好友连接后，可以互看饮食、帮对方记录、互相鼓励',
    'fr.myCode': '我的邀请码', 'fr.copy': '复制', 'fr.copied': '已复制邀请码', 'fr.share': '分享', 'fr.shareText': '一起用 calmate 吧！我的邀请码：{code}',
    'fr.input': '输入好友的邀请码', 'fr.send': '发送好友申请', 'fr.sent': '申请已发送，好友同意后即可连接', 'fr.nowFriends': '已和{name}成为好友', 'fr.became': '已成为好友',
    'fr.noCode': '邀请码不存在', 'fr.own': '这是你自己的邀请码', 'fr.already': '已经是好友或已发送申请', 'fr.fail': '操作失败',
    'fr.incoming': '收到的申请', 'fr.outgoing': '发出的申请', 'fr.list': '我的好友', 'fr.none': '还没有好友', 'fr.add': '添加好友',
    'fr.accept': '同意', 'fr.decline': '拒绝', 'fr.cancel': '取消', 'fr.waiting': '等待同意', 'fr.unfriend': '解除',
    'fr.unfriendConfirm': '要和{name}解除连接吗？之后将无法查看彼此的记录。',
    'push.row': '接收通知', 'push.on': '已开启', 'push.off': '已关闭', 'push.denied': '通知已在浏览器设置中被屏蔽',
    'push.ios': 'iPhone 需在添加到主屏幕的应用里开启通知', 'push.unsupported': '此浏览器不支持通知', 'push.fail': '无法开启通知',
    'bgm.row': '背景音乐', 'sfx.row': '音效',
    'inst.title': '把 Calmate 安装到主屏幕', 'inst.iosTitle': '把 Calmate 添加到 iPhone 主屏幕', 'inst.body': '像 App 一样直接打开，还能收到好友通知',
    'inst.go': '安装', 'inst.later': '以后再说', 'inst.ok': '知道了', 'inst.menu': '安装为 App',
    'inst.ios1': '点 Safari 下方（或上方）的分享按钮', 'inst.ios2': '选择“添加到主屏幕”', 'inst.ios3': '从主屏幕打开 Calmate 后即可开启通知',
    'inst.manual': '请在浏览器菜单（⋮）中选择“安装应用”或“添加到主屏幕”',
    goalRange: '请输入 1~10000 之间的数字', goalTitle: '每日目标热量', goalHint: '也可以帮好友设定目标', meSuffix: '（我）',
    withFriends: '和{n}位好友一起', goalMenu: '设置目标热量', friendsMenu: '好友管理', logout: '退出登录',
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
