"""The Heron Line. Run design.py FIELD_PROJECT with NumPy, SciPy and FFmpeg.
The offline recordings and original artist credits are identified in sources.json.
The two approved guns retain their original texture and spring accents.
Every other sound draws exclusively on field recordings and licensed music.
"""

from pathlib import Path
import sys, hashlib, json
from scipy import signal
import numpy as np
root=Path(__file__).resolve().parent

rate=48000
random=np.random.default_rng(4137)
out=root/'bank'
out.mkdir(exist_ok=True)
report={'sampleRate':rate,'master':{},'clips':{}}
def frames(s):return round(s*rate)
def time(length):return np.arange(frames(length))/rate
def sin(phase):return np.sin(2*np.pi*phase)
def db(d):return 10**(d/20)
def rms(x):return np.sqrt(np.mean(x*x))
def peak(x):return np.abs(x).max()
def norm(x):return x/max(1e-10,peak(x))
def power(x,value):return x/rms(x)*db(value)
def flt(x,hz,kind='lowpass',order=2):
    return signal.sosfilt(signal.butter(order,hz,kind,fs=rate,output='sos'),x,axis=0)
def hp(x,hz):return flt(x,hz,'highpass')
def bp(x,l,h):return flt(x,[l,h],'bandpass')
def squeal(t,hi,lo,transition,fall):
    return (1-np.exp(-t/.0004))*np.exp(-t/fall)*sin(lo*t+(hi-lo)*transition*(1-np.exp(-t/transition)))
def grain(t,lo,hi,fall,attack=.0004):
    return norm(bp(random.normal(size=len(t)),lo,hi))*np.exp(-t/fall)*(1-np.exp(-t/attack))
def env(x,a=.0006,b=.015):
    y=x.copy()
    for part,size in ((y,frames(a)),(y[::-1],frames(b))):
        if size:
            n=min(len(y),size)
            part[:n]*=np.sin(np.linspace(0,np.pi/2,n)).reshape((-1,)+(1,)*(y.ndim-1))**2
    return y
def cut(x,start,length,ratio=1.):
    y=x[frames(start):frames(start+length)]
    if ratio!=1.:y=signal.resample(y,round(len(y)/ratio))
    return norm(env(y,b=.012))
def add(buf,time,x,gain=1.):
    i=frames(time);n=min(len(buf)-i,len(x))
    if n>0:buf[i:i+n]+=x[:n]*gain
def tape(x,k=1.2):return np.tanh(k*x)/np.tanh(k)
def finish_effect(x):
    assert x.ndim==1
    return norm(env(hp(x,34),.00026,.019))
def store(name,x,level=None,loop=False):
    if loop:
        assert x.ndim==2
        y=x
    else:
        y=finish_effect(x)
        if level is not None:y*=db(level)
    write_pcm(name,y,loop)
def write_pcm(name,y,loop=False):
    assert np.isfinite(y).all() and peak(y)<1.001
    pcm=np.rint(y*32760).astype('<i2').tobytes()
    (out/(name+'.s16')).write_bytes(pcm)
    info={'frames':len(y),'channels':(1 if y.ndim==1 else y.shape[-1]),'peak':round(float(20*np.log10(peak(y))),2),'rms':round(float(20*np.log10(rms(y))),2),'sha256':hashlib.sha256(pcm).hexdigest()}
    if not loop:
        info['attackSample']=int(np.flatnonzero(abs(y)>.06*peak(y))[0])
    else:
        first=np.abs(y[0]-y[-1]);info['seam']=round(float(first.max()),6)
        assert np.all(first<.01)
    report['clips'][name]=info

# Recordings use the CC0 designation in Openverse and on the source pages.
# Only tagged files reach the bank. The renderer never needs network access.
from functools import lru_cache
import subprocess as sp
field=Path(sys.argv[1])
desk=field/'lab/parts05'
kit=field/'sources'
staged=json.loads((desk/'cuts.json').read_text())
synthesis={a['id']:a for a in json.loads((kit/'earshot.json').read_text())}
credits={}
report.update(credits=credits,workshop=staged,tools={
'Earshot':{'url':'https://github.com/Leonxlnx/earshot','revision':'613c86743cc912c1dbbbf7a8c54ac472184b5b05'},
'Real SFX':{'url':'https://github.com/Clipwing/skills/tree/edbefcbc3474869e6cc1e8a7ca583b0efd0dab7e/skills/real-sfx','revision':'edbefcbc3474869e6cc1e8a7ca583b0efd0dab7e'},
'Openverse':{'url':'https://openverse.org/','selection':'Audio tagged CC0, with confirmation on its original page. 48 kHz edit from the credited preview.'}})
def identify(tag):
    if tag in credits:return credits[tag]
    if tag.startswith('ear/'):
        slug=tag[4:]
        rec=dict(synthesis[slug],method='Earshot CPU render',name='earshot/'+slug+'.wav')
    else:
        rec=json.loads((kit/(tag+'.json')).read_text())
        assert rec['license']=='cc0' and rec['landing_page_cc0']
        rec['name']='field/'+rec['name']
        rec['method']='Openverse discovery and Real SFX analysis'
    assert hashlib.sha256((kit/rec['name']).read_bytes()).hexdigest()==rec['sha256']
    credits[tag]=rec
    return rec
@lru_cache(maxsize=40)
def read_audio(tag):
    if tag=='parts':
        p=desk/'fit_sfx_track.wav'
        assert hashlib.sha256(p.read_bytes()).hexdigest()==staged['sha256']
    else:p=kit/identify(tag)['name']
    raw=sp.check_output(['ffmpeg','-v','error','-threads','1','-i',p,'-vn','-ar',str(rate),'-ac','2','-f','f32le','-'])
    y=np.frombuffer(raw,'<f4').astype(float).reshape(-1,2)
    assert np.isfinite(y).all() and len(y)>0
    return y
def piece(tag,start,duration,pitch=1.,trim=True):
    segment=read_audio(tag)[frames(start):frames(start+duration)].mean(axis=1)
    if trim:
        # The Real SFX coarse attack time includes the start of the operation.
        # Trim the remaining silence to a fraction of a 120 Hz tick.
        at=np.flatnonzero(abs(segment)>.068*peak(segment))
        if len(at):segment=segment[max(0,at[0]-18):]
    if pitch!=1.:segment=signal.resample(segment,round(len(segment)/pitch))
    return norm(env(segment,.00023,min(duration*.23,.016)))
def master(name,x,tags=(),level=None,loop=False):
    for tag in tags:identify(tag)
    store(name,x,level,loop)
    report['clips'][name]['inputs']=sorted(set(tags))
def inputs(a,b):
    return [k for k,t,*_ in staged['events'] if a<=t<b]


# Five mechanical combinations were time-placed by Clipwing Real SFX.
# These time codes index the isolated workshop recording, never a gameplay film.
hiss=piece('parts',.219,.95,1.,False)
extractor=piece('parts',2.389,.363)
cabinet=piece('parts',3.891,.849)
detent=piece('parts',5.588,.407)
shell=piece('parts',6.986,.436)
door_src=inputs(0,2);rack_src=inputs(2,3);panel_src=inputs(3,5);spring_src=inputs(5,6);shell_src=inputs(6,8)
# The plunger, contact and final catch have different densities.
click=piece('ear/key2',.241,.163,1.31)
pawl=piece('ear/rack',1.204,.212,.9)
# Kestrel. Two indoor recordings, a distinct spring return and a high chirp
# at the rail. The receiver tail clears the next attack at ten frames.
for i in range(3):
    key,at,rate_change=[('29b0cd',1.249,1.04),('a53f74',.127,1.29),('29b0cd',1.247,.935)][i]
    t=time(.49)
    x=.41*squeal(t,269-15*i,94+3*i,.008,.044)+.21*grain(t,98,850,.044)
    x+=.19*squeal(t,2640,1060,.017,.024)
    transient=piece(key,at,.49,rate_change)
    add(x,0.,hp(flt(transient,8160) if i==1 else transient,76),1.81 if i==1 else 2.01)
    add(x,.009,env(bp(shell,720,6200),.0004,.085)[:frames(.056)]*np.linspace(1.,0.,frames(.056)),.24)
    add(x,.048+i*.002,click,.239)
    add(x,.118+i*.003,pawl,.179)
    master('rail'+str(i),tape(x,1.02),[key,'ear/key2','ear/rack',*shell_src],level=-2.83 if i==1 else None)
# Kiln. A wider blast, an underslung panel resonance and a positive rack.
for i,at in enumerate([.731,6.111]):
    t=time(.87)
    x=.74*squeal(t,181,54+i*5,.017,.098)+.54*grain(t,46,440,.102)
    add(x,0.,piece('4941c4',at,.61,.855-.043*i),2.34)
    add(x,.007,piece('a53f74',2.399,.419,.89+.04*i),.67)
    add(x,.027,flt(cabinet,1080),.43)
    add(x,.256,pawl,.32)
    add(x,.382,extractor,.585)
    master('kiln'+str(i),tape(x,.825),['4941c4','a53f74','ear/rack',*rack_src,*panel_src])

# Foley desk. Use the actual strain, release and echo of metal under load.
# Each part is a recorded source window. Delays are from the physical attack.
def dry(seconds):return np.zeros(frames(seconds),float)
def mechanical_layers(seconds,parts,drive):
    x=dry(seconds);used=[]
    for entry in parts:
        at,key,t0,duration,speed,mul,*filt=entry
        if key=='panel':y=cabinet;used+=panel_src
        elif key=='spring':y=detent;used+=spring_src
        elif key=='shell':y=shell;used+=shell_src
        elif key=='rack':y=extractor;used+=rack_src
        else:y=piece(key,t0,duration,speed);used.append(key)
        if key in ['panel','spring','shell','rack']:
            y=cut(y,t0,duration,speed)
        if filt:y=norm(bp(y,*filt))
        if at<0: y=y[::-1];at=-at
        add(x,at,y,mul)
    return tape(x,drive),used
def mechanical(name,seconds,parts,drive=1.,level=None):
    waveform,used=mechanical_layers(seconds,parts,drive)
    master(name,waveform,used,level=level)
    report['clips'][name]['edits']=parts
# The muzzle transients, slides and case strikes above stay exactly as in 05.
# A hit rings for only a few frames. A missed shot skips across the sheet.
for n,(tag,t0,speed) in enumerate([('d19c4c',.387,1.63),('a3bb37',.789,1.34),('ebdbd3',.31,1.24)]):
    mechanical(('hit','hit1','hit2')[n],.217,[(0.,'shell',0,.181,.817+.087*n,.576,151,4300),(.009,tag,t0,.22,speed,1.11),(.008,'panel',0.,.143,1.2+n*.143,.63,190,1870)],1.14)
mechanical('miss',.33,[(0.,'a1369a',.023,.38,1.49,.72,690,12300),(.026,'ebdbd3',.314,.156,1.15,.42)])
mechanical('break',.79,[(0.,'panel',0.,.70,1.15,1.33),(0.,'ebdbd3',0,.17,.72,.74),(.019,'77193b',.11,.699,1.24,.84),(.113,'61455e',2.92,.52,1.14,.55),(.229,'a3bb37',.804,.29,.88,.43)],1.3)
# Brake blast and a pass over metal, with a different bite at the end of the dash.
mechanical('dash',.39,[(0.,'6b5284',0.,.62,1.72,.52,320,8400),(.005,'77a31d',.149,.683,1.87,1.05,52,3850),(.012,'2204ba',.221,.444,1.53,.61,52,1180)],1.16)
mechanical('ready',.245,[(0.,'4c2715',.008,.230,1.04,.94),(.049,'ebdbd3',0.,.135,1.07,.6)],1.16)
# One rough drag rises under the eye's three vane locks. The flanker winds a
# drill and its catch snaps twice, twice. The accessible phrase retains its attack.
for i in range(12):
    source=i//4
    span=1+(i%4)//2
    t=time(.60*span+.005)
    u=t/(span*.6);machine=i%2
    x=dry(.60*span+.005)
    def ramp(tag,a,d,weight,top,lo,hi):
        raw=read_audio(tag)[frames(a):frames(a+d)].mean(1)
        raw=norm(bp(raw,lo,hi))
        # Change the playback speed of the recording as the motor grips.
        position=(u*(1-top)+u*u*top)*(len(raw)-1)
        texture=np.interp(position,np.arange(len(raw)),raw)
        return norm(env(texture,.0015,.018))*weight
    if not machine:
        tag,a,d=[('727620',1.53,.614),('77a31d',.264,.58),('7d1172',.128,.48)][source]
        x+=ramp(tag,a,d,.88,.17,170,4450)*(.35+.86*u)
        x+=ramp('6b5284',.067+.053*source,.93,.617,.135,690,7800)*(.13+.72*u)
        x+=ramp('61455e',.38+.015*source,.58,.624,.21,520,5940)*(.32+.57*u)
        keys=[tag,'6b5284','61455e','ebdbd3','a3bb37']
        for j,s in enumerate([0,.222,.429]):
            add(x,span*s,piece('ebdbd3',0.,.183,.77+.09*source+.09*j),.77+.07*j)
            add(x,s*span+.006,piece('a3bb37',(.379,.804,1.049)[j],.149,.76+.12*j),.53)
    else:
        x+=ramp('61455e',.468,.566,.97,.39,138,4950)*(.70+.43*u)
        tag,a,d=[('078965',.001,.82),('cc1edb',.00,.84),('d32f96',.063,.74)][source]
        x+=ramp(tag,a,d,.79,.18,310,7350)*(.53+.47*u)
        x+=ramp('3eae50',.025,.828,.45,.06,88,2560)*(.32+.66*u)
        keys=['61455e',tag,'3eae50','d32f96','a1369a']
        for j,s in enumerate([0,.096,.322,.436]):
            add(x,s*span,piece('d32f96',.04 if j%2==0 else .498,.244,.72+j*.137),.73)
            add(x,s*span+.014,piece('a1369a',.029,.184,.71+.219*j),.58)
    add(x,.6*span-.083,piece('286275',1.009,.122,1.68),.85)
    master('wind'+str(i),tape(x,1.67),keys+['286275'])
# Release is a dry compressed-air thump. A near miss tears past on just one side.
mechanical('bolt',.438,[(0.,'286275',1.009,.319,1.67,1.06),(.004,'77193b',.113,.51,1.49,.69),(.013,'3eae50',.05,.452,1.36,.41,430,4800),(.049,'spring',0.,.22,1.51,.44)],1.2)
mechanical('pass',.27,[(0.,'c63a83',.313,.47,1.98,.61,540,13200),(-.009,'77a31d',.217,.39,1.68,.78)],1.28)
mechanical('pain',.53,[(0.,'f9efd4',0,.84,1.1,1.18,54,1700),(.005,'77193b',.1,.42,.76,.77),(.014,'panel',0,.41,.76,1.02),(.088,'a3bb37',1.039,.26,.81,.39)],1.23)
# Tighten, seal, lock. The relay uses a longer chain run and a heavy stop.
mechanical('repair',.56,[(0.,'ebdbd3',.003,.149,.92,.79),(.046,'cc1edb',0.,.303,.86,1.07),(.146,'6b5284',0,.419,1.37,.241),(.101,'108092',.04,.42,1.47,.84),(.296,'rack',0.,.195,1.31,.91),(.308,'d19c4c',.391,.34,1.27,.64)],1.14)
mechanical('gate',.746,[(0.,'d19c4c',.39,.51,1.01,1.16),(.025,'7d1172',.126,.475,1.12,.85),(.127,'61455e',.397,.589,1.23,.88),(.411,'a3bb37',.804,.331,.85,.77)],1.09)
mechanical('switch',.359,[(0.,'rack',0,.17,1.22,.93),(.115,'ebdbd3',.315,.17,.88,.63),(.14,'spring',0.,.189,1.,.61)])
mechanical('skid',.312,[(0.,'77a31d',.183,.51,1.74,1.),(.041,'078965',.009,.31,1.43,.44)])
mechanical('collapse',.941,[(0.,'f9efd4',0,.84,.83,.97),(.017,'d19c4c',.34,.72,.83,.88),(.085,'a3bb37',.37,.82,1.11,.57),(.139,'61455e',2.779,.653,1.21,.55)],1.12)
# Door closing is the last event if the player takes the train. Boiler Floor
# uses a coupling slam and a pressure release. Losing leaves a bent gate dragging.
mechanical('clear',1.33,[(0.,'f9efd4',0.,1.4,.91,1.),(.038,'6b5284',0,1.52,1.35,.67,150,7200),(.101,'7d1172',.108,.64,.91,.72),(.319,'ebdbd3',.314,.38,.82,.62),(.571,'d19c4c',.387,.72,1.04,.81)],1.08)
mechanical('loss',1.59,[(0.,'panel',0.,.78,.74,1.),(.024,'727620',1.31,1.01,.79,.551,120,3900),(.196,'77a31d',.149,1.18,.88,.86),(.886,'f9efd4',0.,.84,.77,.96)],1.34)
# The clock uses a single trip dog, then two crossing strikes per second.
mechanical('tick',.153,[(0.,'4c2715',.022,.134,1.25,1.),(.007,'a3bb37',.799,.124,1.,.51)])
mechanical('last',.48,[(0.,'a3bb37',.374,.28,1.11,1.),(0.,'shell',0.,.2,1.2,.73),(.136,'a3bb37',.795,.29,1.03,1.02),(.136,'shell',0.,.257,1.17,.77)],1.05)
mechanical('board',.89,[(0.,'ebdbd3',.002,.145,.87,.85),(.072,'b7adc3',.593,.825,1.19,.79),(.139,'3eae50',0,.59,1.32,.42),(.324,'d19c4c',.385,.394,1.08,.88)])
mechanical('select',.097,[(0.,'4c2715',.03,.095,1.27,.85)])
mechanical('latch',.205,[(0.,'ebdbd3',0.,.183,1.,1.),(.058,'108092',.009,.187,1.51,.71)])
x=dry(1.261)
add(x,0.,hiss,1.)
add(x,0.,piece('ebdbd3',.31,.154,.83),.54)
add(x,.31,piece('727620',.836,1.23,1.72),.33)
add(x,.575,flt(cabinet,520),.32)
master('doors',tape(x,1.09),[*door_src,*panel_src,'727620','ebdbd3'])
for i,(tag,at,length,ratio) in enumerate([
    ('5aa539',0.,.293,1.030),('b7758f',0.,.297,.984),
    ('9227ba',1.369,.24,1.047),('9227ba',5.829,.269,.94),
    ('10ed93',2.621,.208,.85),('10ed93',3.879,.193,.90)]):
    layers=[(0.,tag,at,length,ratio,1.1)]
    if i>=4:
        layers+=[(.008,'8f01e6',4.364 if i==4 else 9.699,.26,.692,.42,60,2050)]
    else:
        layers+=[(.006,'a3bb37',.377 if i%2==0 else .798,.11,.73+.039*i,.165,160,4520)]
    mechanical('sole'+str(i),.253,layers,.96,-1.85 if i in (2,3) else None)


def join(x,length=.03):
    n=frames(length)
    mid=(x[0]+x[-1])*.5
    x=x.copy()
    w=np.sin(np.linspace(0,np.pi/2,n))[:,None]**2
    x[:n]=mid*(1-w)+x[:n]*w
    x[-n:]=mid*(1-w[::-1])+x[-n:]*w[::-1]
    return x
def periodize(x,length,overlap=.4):
    total=frames(length);n=frames(overlap)
    x=x[:total+n].copy()
    a=np.linspace(0,np.pi/2,n)[:,None]
    x[:n]=np.sin(a)*x[:n]+np.cos(a)*x[total:total+n]
    return x[:total]

# The two musical edits are from Shane Ivers' Eyesplit (2016).
# Source 154 BPM. Four beats per bar, 1.44 s per bar after varispeed.
# No generated music or MIDI instruments. Capture the transient just before beat one.
licensed=field/'iron/music'
info=json.loads((licensed/'eyesplit.json').read_text())
assert info['sha256']=='1c6215115f86d0211e09dc0144e259080cd954ed547310733f8ecef2c495a7af'
track=licensed/'eyesplit.mp3'
assert hashlib.sha256(track.read_bytes()).hexdigest()==info['sha256']
live=sp.check_output(['ffmpeg','-v','error','-threads','1','-i',track,'-vn','-ar',str(rate),'-ac','2','-f','f32le','-'])
band=np.frombuffer(live,'<f4').reshape(-1,2).astype(float)
bar=69120
def phrase(start,count):
    i=frames(.014+start*240/154)
    raw=band[i:i+frames(count*240/154)].copy()
    assert len(raw)==frames(count*240/154)
    section=signal.resample_poly(raw,231,250,axis=0,padtype='line')[:count*bar]
    assert len(section)==count*bar
    # Symmetric sub-frame fades leave a few ms of headroom before the pick attack.
    return env(section,.003,.006)
# Kestrel's first trigger drops onto bar one of the riff. Each platform enters
# the same performance at its own phrase. A slow run hears the whole sequence.
excerpts=[(1,16),(21,16),(63,16)]
arr=np.concatenate([phrase(*p) for p in excerpts])
def iron_master(x,gain):
    # Leave space for the centre of the attack on a small speaker.
    y=hp(x,38)
    focus=bp(y,1450,3800)
    y-=focus*.18
    y=power(y,gain)
    return join(np.tanh(y*1.14)*.902,.002)
master('pressure',iron_master(arr,-13.1),[],loop=True)
# Put the mutes and kick behind concrete while the player studies the room.
# The opening four bars here are guitar alone, followed by the same part with the kit.
available=phrase(17,8)
a=flt(available,660)
a+=.091*flt(available,3100)
a+=np.roll(a[:,::-1],frames(.18),axis=0)*.119
a=power(a,-15.)
master('pulse',join(tape(a,.87)*.77,.007),[],loop=True)
report['master']['eyesplit']=dict(info,title='Eyesplit',year=2016,bpmOriginal=154,barSamples=bar,changes='Selected bars, reordered, faster tape speed, loops and filters. Dynamic game mix.',phrases={'pressure':excerpts,'pulse':[(17,8)]})
for k in ('pressure','pulse'):report['clips'][k]['score']='eyesplit'

# The beds are electric trains at Zwolle. The machinery room adds a tractor
# engine captured at idle. There are no pitched oscillators in the station.
for i,(roomname,start) in enumerate([('boiler',56.86),('gallery',8.55),('platform',33.)]):
    take=read_audio('41b81a')[frames(start):frames(start+7.)]
    room=periodize(flt(hp(take,64),5300 if i==0 else 6300),6.4,.51)
    t=time(6.4)
    tags=['41b81a']
    if i==0:
        motor=read_audio('1de5fa')[:frames(7.21)]
        air=periodize(bp(motor,53,1420),6.4,.48)
        room=power(room,-18.)+power(air,-21.6)
        tags+=['1de5fa']
    elif i==1:
        room=power(room,-18.)+power(flt(np.roll(room,frames(.231),axis=0),870),-24.)
    else:
        platform=read_audio('41b81a')[frames(42.):frames(48.4)]
        rail=norm(platform.mean(axis=1))*np.sin(np.pi*t/6.4)**2
        room=power(room,-18.3)+rail[:,None]*np.stack((np.linspace(.181,.064,len(t)),np.linspace(.035,.232,len(t))),axis=1)
    room=power(join(room,.009),-16.)
    master(roomname,room*min(1.,.945/peak(room)),tags,loop=True)
x=dry(1.86)
add(x,0.,piece('41b81a',50.43,4.099,2.19,False),1.063)
add(x,.036,piece('132b55',12.,3.,1.76,False),.56)
add(x,0.,flt(detent,1300),.48)
for j,start in enumerate((.119,.431,.68,.896,1.08,1.246,1.393,1.517)):
    axle=piece('a3bb37',.38 if j%2==0 else .805,.18,.67+.059*j)
    add(x,start,axle,.45-j*.033)
    add(x,start+.041,axle,.26-j*.019)
master('traction',tape(env(x,.0006,.29),1.20),['41b81a','132b55','a3bb37',*spring_src])
mechanical('arrival_gallery',.99,[(0.,'ebdbd3',0.,.143,1.,.82),(.047,'727620',.83,1.44,1.99,.89),(.499,'3eae50',.003,.50,1.16,.47)])
mechanical('arrival_platform',1.10,[(0.,'spring',0.,.14,1.17,.9),(.033,'6b5284',.002,1.09,1.36,.71),(.187,'7d1172',.11,.721,1.13,.77),(.48,'a3bb37',.803,.36,1.22,.55)])
# The guard opens with one short ratchet and a scraped spring. Contact
# couples a steel strike to an air brake. Alternate the two strikes so
# consecutive returns have different decay envelopes.
mechanical('brace',.172,[
    (0.,'108092',.04,.136,1.52,1.04,380,9400),
    (.008,'77193b',.117,.23,1.86,.97,170,7000),
    (.071,'ebdbd3',.003,.084,1.51,.61)],1.27)
# Keep each recorded steel catch and its latch at 44 ms. The bowed tail
# of the old plate gives way to air pressure and slow, scattered debris.
steel0=[
    (0.,'6c4f16',0.,.46,.79,1.31,46,1240),
    (.0006,'13bad7',.003,.176,1.12,1.15,410,12160),
    (.002,'e9d9c7',.002,.354,.76,.95,67,6520),
    (.044,'49a159',1.607,.194,1.27,1.05,730,10120),
    (.048,'2204ba',.493,.315,1.68,.74,580,9380),
    (.069,'286275',.93,.621,1.95,.57,141,7210),
    (.195,'61455e',2.93,.363,1.1,.33,577,6400)]
steel1=[
    (0.,'e9d9c7',0.,.48,.93,1.09,61,8100),
    (.002,'9a0c70',.102,.42,.68,1.36,42,1410),
    (.003,'13bad7',.004,.152,1.56,1.02,1010,13100),
    (.044,'b8bab1',.152,.218,1.08,.88,590,8100),
    (.050,'c63a83',.291,.353,1.91,.73,612,9150),
    (.077,'3eae50',.047,.611,1.67,.65,148,6110),
    (.183,'a3bb37',.79,.215,.99,.32,311,7330)]

# Each blast layer specifies its entrance, recording, source window, speed,
# relative weight, passband and exponential decay time in seconds.
def blast_return(name,seconds,steel,steel_seconds,steel_drive,layers):
    contact,steel_inputs=mechanical_layers(steel_seconds,steel,steel_drive)
    contact=finish_effect(contact)
    t=time(seconds)
    # Let the latch through again when the picture unfreezes.
    steel_envelope=np.interp(t,
        [0.,.008,.025,.038,.043,.055,.083,.145],
        [1.,1.,.26,.19,.77,.71,.22,0.])
    caught=dry(seconds)
    add(caught,0.,contact)
    caught*=steel_envelope

    blast=dry(seconds)
    for at,tag,start,span,speed,weight,low,high,decay in layers:
        recorded=piece(tag,start,span,speed)
        band=norm(bp(recorded,low,high))
        elapsed=np.arange(len(band))/rate
        add(blast,at,band*weight*np.exp(-elapsed/decay))
    blast=env(hp(tape(blast,1.08),34),.00026,.030)
    # Make the first wavefront broad, with a short opening in the midrange
    # for the mechanical latch. The sub-pressure continues through it.
    low=flt(blast,185)
    notch=np.interp(t,[0.,.037,.044,.058,.075],[1.,1.,.44,.55,1.])
    blast=low+(blast-low)*notch
    # Use the available peak space; the first eight milliseconds remain
    # bit-identical to the previous metal impact and the peak cannot rise.
    gain=.96/max(peak(blast),1e-10)
    moving=abs(blast)>1e-9
    room=(1-np.sign(blast[moving])*caught[moving])/abs(blast[moving])
    gain=min(gain,room.min())
    result=caught+blast*gain
    write_pcm(name,result)
    report['clips'][name].update(
        inputs=sorted(set(steel_inputs+[row[1] for row in layers])),
        edits=steel,blastLayers=layers)

# A fast container kick, two different distant pressure arrivals, and a
# train brake opening behind them. The scraped steel and pulley are the
# last sounds left. Slowing each field take preserves its irregular decay.
blast_return('return0',1.168,steel0,.545,1.60,[
    (.008,'4941c4',.731,.34,.82,1.12,165,6500,.100),
    (.012,'4941c4',.731,.63,.40,1.63,43,117,.48),
    (.018,'e9d9c7',.002,.53,.52,.71,47,215,.36),
    (.023,'a53f74',2.399,.52,.49,1.04,166,1410,.40),
    (.079,'6b5284',.00,.75,.66,.65,260,2300,.26),
    (.116,'4941c4',6.111,.46,.54,.73,65,620,.31),
    (.229,'9a0c70',.102,.42,.49,.35,95,840,.31),
    (.334,'61455e',2.92,.47,.68,.26,430,3300,.21),
    (.497,'3eae50',.047,.72,.83,.21,180,1150,.38),
    (.634,'a3bb37',.79,.30,.68,.13,360,2350,.20),
    (.808,'2204ba',.493,.35,.72,.10,410,1780,.18)])
# The second take folds steel inward, followed by a wider slap and a
# staggered roll. Its late air and pipe movements use different takes.
blast_return('return1',1.137,steel1,.521,1.49,[
    (.008,'a53f74',2.399,.34,.79,1.13,180,6040,.113),
    (.012,'4941c4',6.111,.67,.46,1.58,44,124,.47),
    (.020,'6c4f16',.00,.45,.48,.76,51,183,.30),
    (.028,'4941c4',6.111,.58,.57,1.24,157,1500,.37),
    (.089,'286275',.93,.55,.68,.63,245,2370,.31),
    (.144,'a53f74',.127,.45,.42,.72,68,580,.27),
    (.263,'e9d9c7',.002,.49,.53,.37,92,740,.35),
    (.397,'c63a83',.291,.36,.67,.28,460,3100,.24),
    (.535,'6b5284',.17,.77,.91,.23,185,1190,.32),
    (.683,'61455e',2.92,.34,.72,.16,380,2150,.20),
    (.836,'a3bb37',.374,.28,.76,.10,340,1850,.16)])
mechanical('riposte',.388,[
    (0.,'9a0c70',.099,.29,1.34,.94,60,6500),
    (.003,'6c4f16',0.,.37,1.09,1.01,52,1740),
    (.012,'77193b',.18,.233,1.87,.77,560,12500),
    (.062,'61455e',2.91,.36,1.33,.75,256,9280)],1.49)
# Siding. A rusty gate loads the relief valve in two pulls. A pipe shock
# precedes a real train brake opening. The hiss trails off over the drain.
mechanical('valve',.576,[
    (0.,'4c2715',.022,.229,.81,1.08,354,8100),
    (.009,'727620',1.573,.419,1.23,.84,91,3800),
    (.098,'a3bb37',.791,.172,1.17,.43),
    (.215,'108092',.041,.192,.95,.83),
    (.238,'7d1172',.101,.352,.95,.55,145,4100)],1.08)
mechanical('steam',.645,[
    (0.,'ebdbd3',.003,.15,.78,.62),
    (.003,'3eae50',.047,.58,1.04,.93,210,7790),
    (.007,'6b5284',.068,.92,1.38,.73,480,12100),
    (.012,'286275',.93,.732,1.36,.63,62,4250),
    (.40,'a3bb37',.379,.17,1.06,.32)],1.27)
# A boot catches the rail, then a short, low scrape breaks into a finer
# trailing rasp. Keep the higher, ratcheting skid for the flanking tell.
mechanical('glide',.281,[
    (0.,'9227ba',5.829,.19,.81,.94,62,1620),
    (.004,'2204ba',.235,.322,1.14,.91,95,2410),
    (.021,'c63a83',.339,.342,1.38,.46,680,6150)],1.32)
# A socket hit rings well above the rifle's report. Keep both of the
# recorded plate's close upper partials, with a much shorter hammer tick.
rim=[
    (0.,'f9efd4',0.,.079,1.81,.57,1700,7400),
    (.002,'6c4f16',.036,.574,1.13,.97,1710,2550),
    (.004,'6c4f16',.028,1.270,2.93,.74,1150,1440)]
bell,metal=mechanical_layers(.444,rim,.98)
master('headshot',bell*np.exp(-time(.444)*6.7),metal)
report['clips']['headshot'].update(edits=rim,decay=6.7)
assert len(report['clips'])==62
assert set(credits)==set(k for c in report['clips'].values() for k in c.get('inputs',[]))
assert all(c.get('attackSample',0)<800 for c in report['clips'].values()),[(n,c['attackSample']) for n,c in report['clips'].items() if c.get('attackSample',0)>=800]
report['credits']=dict(sorted(credits.items()))
(root/'sources.json').write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n')
print('Clips',len(report['clips']),'field sources',sum('ear/' not in tag for tag in credits),'Earshot',sum('ear/' in tag for tag in credits))
print('Bank bytes',sum(p.stat().st_size for p in out.glob('*.s16')))
