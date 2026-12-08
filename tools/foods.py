"""Builds server/assets/foods.tsv.gz from the MFDS food nutrition data.

Source: 공공데이터포털 "전국통합식품영양성분정보(음식) 표준데이터" (data.go.kr 15100070),
downloaded as JSON from the dataset page (two pages of 10,000 rows).

    python tools/foods.py page1.json page2.json

Keeps one row per (name, maker): measured values beat calculated ones, and
restaurant values beat school or company meals. Columns: id, name, maker,
unit (g/ml), serving, then kcal, carb, protein, fat, fiber, sugar (g) and
sodium (mg) per 100 g or ml.
"""
import gzip, json, re, sys
from pathlib import Path

# FOOD_ORIGIN_CD: 1 home (measured), 3 restaurant (measured), 2 franchise,
# 4 restaurant (calculated), 7 company meals, 6 high school, 5 primary school.
RANK = {'1': 0, '3': 1, '2': 2, '4': 3, '7': 4, '6': 5, '5': 6}


def num(s):
    return s if s.strip() else ''


best = {}
for f in sys.argv[1:]:
    for r in json.load(open(f, encoding='utf-8')):
        name = ' '.join(r['FOOD_NM'].replace('_', ' ').split())
        maker = '' if r['REST_NM'] == '해당없음' else r['REST_NM'].strip()
        key = (name, maker)
        if key in best and RANK[best[key][0]] <= RANK[r['FOOD_ORIGIN_CD']]:
            continue
        unit = r['NUT_CON_SRTR_QUA'].removeprefix('100')
        m = re.fullmatch(r'(\d+(?:\.\d+)?)(g|ml)', r['FOOD_SIZE'])
        serving = m.group(1) if m else ''
        row = [re.sub(r'\D', '', r['FOOD_CD']), name, maker, unit, serving, r['ENERC'], num(r['CHOCDF']), r['PROT'], num(r['FATCE']),
               num(r['FIBTG']), num(r['SUGAR']), num(r['NAT'])]
        best[key] = (r['FOOD_ORIGIN_CD'], row)

rows = sorted((v[1] for v in best.values()), key=lambda r: r[0])
out = Path(__file__).resolve().parent.parent / 'server' / 'assets' / 'foods.tsv.gz'
out.parent.mkdir(exist_ok=True)
with open(out, 'wb') as raw, gzip.GzipFile(fileobj=raw, mode='wb', mtime=0) as gz:
    gz.write(''.join('\t'.join(r) + '\n' for r in rows).encode())
print(f'{len(rows)} foods -> {out} ({out.stat().st_size // 1024} KB)')
