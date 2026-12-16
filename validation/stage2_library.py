import json


def seed(profile):
    def entry(i):
        return dict(url=f'https://example.org/{i}',title=f'Страница {i}',visited=1700000000+i)
    data=dict(history=[entry(i) for i in range(2000)],bookmarks=[entry(i) for i in range(2000)],
              downloads=[dict(id=i,name=f'{i}.bin',path='',received=10,total=10,status='Готово')
                         for i in range(100)])
    (profile/'library.json').write_text(json.dumps(data,ensure_ascii=False,indent=2),encoding='utf-8')


def run(env,row):
    from collect_diagnostics import trace
    from stage2_common import result
    directory=env.b.directory
    stages={name:trace(directory,name)['elapsed_ms'] for name in ('entry','library_loaded','window_ready')}
    row['stages_ms']=stages
    row['entry_to_library_ms']=stages['library_loaded']-stages['entry']
    d=env.b.state()['diagnostics']
    row['metrics']={k:v for k,v in d.items() if k.startswith('library_')}
    return result(row,history=d['library_history_entries_count']==2000,bookmarks=d['library_bookmarks_count']==2000,
                  downloads=d['library_downloads_count']==100,load=d['library_load_us']<100000,
                  order=stages['entry']<=stages['library_loaded']<=stages['window_ready'])
