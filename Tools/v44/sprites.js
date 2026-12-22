function goodsSprites() {
  const sprites = {};
  function paint(name, colors, rows) {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 24;
    const ctx = canvas.getContext('2d');
    const palette = colors.split(' ');
    const width = Math.max(...rows.map(row => row.length));
    const left = Math.floor((24 - width) / 2);
    const top = Math.floor((24 - rows.length) / 2);
    for (const outline of [true, false]) {
      rows.forEach((row, y) => [...row].forEach((ch, x) => {
        if (ch === '.') return;
        const i = x + left, j = y + top;
        if (outline) {
          ctx.fillStyle = '#39263f';
          ctx.fillRect(i - 1, j, 3, 1);
          ctx.fillRect(i, j - 1, 1, 3);
        } else {
          ctx.fillStyle = '#' + palette[parseInt(ch, 16)];
          ctx.fillRect(i, j, 1, 1);
        }
      }));
    }
    sprites['assets/goods/' + name + '.png'] = canvas.toDataURL('image/png');
  }

  // Fan of wheat tied with a vermilion ribbon.
  paint('grain', '492841 874336 c36a34 f79b32 ffd858 fff09b fffde4 a32845 e7474b ff9470', [
    '.........5',
    '........564',
    '...5....543....5',
    '...54.5413154.45',
    '...4315541554134',
    '.5412144324312154',
    '.6541312151231544',
    '..44315443541443',
    '54.231553354132.45',
    '655143244342341554',
    '.5442341221432443',
    '..23412543452143',
    '....2332434323',
    '.....12423231',
    '...8980777770898',
    '...7827988887287',
    '....70777777707',
    '...87.2342342.78',
    '...7.342343432.7',
    '.....32.32.32'
  ]);
  // Scored country loaf with a flour-dusted crown.
  paint('bread', '592942 873534 b74a27 e37432 ffab47 ffd882 fff2b4 fffce5', [
    '...........111111',
    '........13345544321',
    '......14551345655432',
    '....13566542344554432',
    '...156135654234444332',
    '..1565413465423343321',
    '.15665542234432333221',
    '.4551355432233322211',
    '3455412344323322111',
    '344544211333322110',
    '2333444323322110',
    '12333333322110',
    '.12222221110',
    '..01111100'
  ]);
  // A cut wheel with a pale upper edge and deep pockets.
  paint('cheese', '662b39 9e4134 cd5b2b f48a29 ffba35 ffda58 ffee89 fffbc7', [
    '...........33333',
    '.........456666653',
    '.......456667666665',
    '.....456633466665665',
    '...45666655666533565',
    '.4566676666666655665',
    '67777766666666666665',
    '45555577777776666654',
    '45334555555557777774',
    '44123555445555555543',
    '44544554123555533443',
    '34444454123555412443',
    '33441444454444444432',
    '22333344444444444332',
    '..12223333444133322',
    '......122233332221',
    '..........11111'
  ]);
  // Two folded layers of blue silk, a gold selvage and a rose sash.
  paint('cloth', '392745 493870 5652a2 637ade 79bafe a3eeff ecffff a84c31 f89939 ffe289 912c59 db416d ff7a89 ffbf9e', [
    '...........1111',
    '.........14554431',
    '.......14559834431',
    '.....14559834334431',
    '...14559834abcc33431',
    '.14559834abcdcb334431',
    '1559834abcdcb33444551',
    '14334abcdcb334455321',
    '323abcdcb33445532101',
    '23bcdcb33445532101341',
    '123bb3344553210134531',
    '012a3455321013455321',
    '341a43210134553211',
    '254a210134553211',
    '125a0134553211',
    '.12a34553211',
    '..1a33211',
    '...1111'
  ]);
  // Amber ale with a pewter handle, rim and overflowing head.
  paint('ale', '572b41 8a3931 c35a26 f69726 ffca39 ffea85 fff5c9 fffefa e9bf89 634864 9488a4 d0d6e3 efffff', [
    '.....6666',
    '....677776.66',
    '..6677777767766',
    '.677777777777676',
    '6777776677777766',
    '6776766666766688',
    '866686668668880',
    '.8868bbb866bba0bbbba',
    '.0a68a999889990a99aba',
    '.016824433332109..9bc',
    '.01684543434210....bc',
    '.01884543434210....bc',
    '.02354543434210...abc',
    '.02354332343210..aba',
    '.023433322332109aba',
    '.01232332232110aaa',
    '.01121121121110',
    '.9bccbbbbbbbaa9',
    '.9aba9aaaaa9aa9',
    '..999999999999'
  ]);
  return sprites;
}

;
function iconSprites() {
  const colors = {
    '#':'#352238', a:'#714050', b:'#ab6049', c:'#e29156', d:'#ffc67e',
    e:'#ffe3ac', f:'#fff9df', g:'#ffcf45', h:'#fff995', i:'#e38226',
    j:'#a63155', k:'#ed5258', l:'#ff9180', m:'#513e64', n:'#8278a0',
    o:'#b8c4db', p:'#e3f2f8', q:'#145163', r:'#19848a', s:'#58c6be',
    t:'#a4fae0', u:'#b583b2', v:'#794478'
  }
  const result = {}
  function draw(name, pattern) {
    const rows = pattern.trim().split('\n')
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 16
    const ctx = canvas.getContext('2d')
    const left = Math.floor((16 - Math.max(...rows.map(row => row.length))) / 2)
    const top = Math.floor((16 - rows.length) / 2)
    if (left < 1 || top < 1) throw Error(name)
    for (const outline of [true, false]) {
      rows.forEach((row, y) => [...row].forEach((pixel, x) => {
        if (pixel === '.') return
        if (!colors[pixel]) throw Error(name + pixel)
        ctx.fillStyle = colors[outline ? '#' : pixel]
        if (outline) {
          ctx.fillRect(left+x-1, top+y, 3, 1)
          ctx.fillRect(left+x, top+y-1, 1, 3)
        } else ctx.fillRect(left+x, top+y, 1, 1)
      }))
    }
    result['assets/ui/icons/' + name + '.png'] = canvas.toDataURL()
  }
  draw('market', `
..llffllffll..
..kkffkkffkk..
.kkkffkkffkkk.
lkkfeekkeefkkk
kkkfffkkfffkkk
jjjeeekkeeejjj
.jj#eejjee#jj.
.ca########ab.
.da.qs..hr.ab.
.ca.rkghsr.ab.
.dddddddddddc.
.bccccccccccb.
.cadrrrrrrabc.
.babqqqqqqabb.
`)
  draw('bank', `
......gg......
.....hggi.....
....tsssrq....
..tssshgsrrq..
.tssshgigrrrq.
ssrrrriirrrrqq
fffffffffffffe
.aba.aba.aba..
.fd..fd..fd...
.ed..ed..ed...
.ed..ed..ed...
.bbb.bbb.bbb..
.effffffffffe.
ddddddddddddcc
`)
  draw('settings', `
......fp......
......po......
..fp..oo..pp..
..ppoppppoon..
...opfpppon...
...pommmmno...
fpopm....mnoon
oooom....mnoon
...onmmmmno...
...onnoonon...
..nooooooonn..
..no..nn..on..
......nn......
......nm......
`)
  draw('flag', `
.hh..........
.hi..llll....
.bakkkkkklllk
.dakkkhkkkkkk
.dakkhghkkkk.
.dakggiggkk..
.dakkgigkkk..
.dajkkgkkjkk.
.da.jjjkkkjjj
.da....jjj...
.da..........
.ca..........
.ca..........
.ca..........
`)
  draw('scroll', `
.ffffffffffe..
feeeeeeeeedcc.
edbffffffedbb.
.bbfeeeeeed...
..cfebbbbed...
..cfeeeeeed...
..cfebbbeed...
..cfeeeeeed...
..cfebbbbed...
..cfeeeejkj...
..cfeedklkkj..
..dffffjkkjfd.
..cddddcjjeec.
...bbbbb.j.j..
`)
  draw('cart', `
...ffffff.....
..ffeeeeef....
.fedeeddeef...
.feceeeceef...
.edcdddcddd...
dddddddddddddc
cbbbcbbbcbbbba
.cccbcccbccba.
.bbbbbbbbbbaa.
..mmm....mmm..
.mgigm..mgigm.
.igfgb..igfgb.
.mgigb..mgigb.
..bbb....bbb..
`)
  draw('coin', `
....hhhhgg....
..hhgggggggi..
.hfgiiiiigggi.
.hgihhgggiigi.
hgihggghggiggi
hgihgghfhgiggi
hgigghfffgiggi
hgigggfhggiggi
ggigggggggigii
ggiggggggiigii
.ggiiggiiigii.
.igggiiiiigii.
..igggggggii..
....iiiiii....
`)
  draw('calendar', `
...p......p...
.llolllllloll.
kkkakkkkkkakkk
kkkkkkkkkkkkkj
jjjjjjjjjjjjjj
fffffffffffffe
ffmmfmmfmmfffe
ffmmfmmfmmfffe
fffffffffffffe
ffmmfmmfkkfffe
ffmmfmmfkkfffe
feeeeeeeeeeeed
dddddddddddddc
.bbbbbbbbbbbb.
`)
  draw('crate', `
dddddddddddddc
dfcccccccccdfb
dcabbbbbbaddcb
dcbcabccaddcab
dcbcabcaddcabb
dcbcabaddcabcb
dcbcaaddcabcbb
dcbcaddcabccbb
dcbaddcabccabb
dcaddccabccabb
dcddcacabccabb
cddcaaaaaaaaab
cfccccccccccfb
bbbbbbbbbbbbba
`)
  draw('ledger', `
.tttttttttts
tsrsrrrrrrrq
srgrrrrrrrrq
srgrggggggrq
srgrhhhhhgrq
srgrrrrrrrrq
srgrrrrrrrrq
srgrrrrrrrrq
srgrrrrrrrrq
srgrrrrrrrrq
qrrrrrrrrrqq
qfffffffffe.
qeeekjeeeed.
.qqqkjqqqqqq
`)
  draw('compass', `
.....ghgg.....
.....i..i.....
....hhgggg....
..hgqrrrrqgi..
.hgrssssskrgi.
.hrsstslkjsri.
hgrstslkkjssri
hgrsslkkjsssri
hgrsspfjssssri
gqrspffossssri
.gspffossssri.
.igpoossssrgi.
..igqrrrrqgi..
....iiiiii....
`)
  draw('mail', `
.ffffffffffff.
febeeeeeeeebef
feebeeeeeebeef
feeebeeeebeeef
feeeebeebeeeef
feeeeajkaeeeef
feedbklkkbdeef
fedbejkkjebdef
fdbeeeddeeebdf
fcddddddddddcf
.cccccccccccc.
`)
  draw('receipt', `
ff.ff.ff.ff
feeeeeeeeed
feeeeeeeeed
febbbeeaaed
feeeeeeeeed
febbeeeaaed
feeeeeeeeed
febbbeeaaed
feeeeeeeeed
ferrrrrrred
feeeeeeeeed
feeeeeekked
feeeeeeeeed
ed.ed.ed.ed
`)
  draw('pin', `
...llll...
.llkkkkkk.
.lfkkkkkj.
lfkkjjkkkj
lkkj..jkkj
lkkj..jkkj
kkkj..jkkj
kkkkjjkkkj
.kkkkkkkj.
.kkkkkkjj.
..kkkkjj..
...kkjj...
....kj....
....jj....
`)
  draw('home', `
......ll..dd..
.....lkk..cb..
....lkkkkkcb..
...lkkjjkkk...
..lkkjffjkkk..
.lkkjfeefjkkk.
lkkjfehgefjkkk
jjjfeeddeefjjj
..beeeeeeeeb..
..beeqrrqeeb..
..beersrqeeb..
..beersrgeeb..
..bdcrsrqcdb..
..bbbaaaabbb..
`)
  return result
}

;
function frameSprites(){
 const result={}
 for(const mode of ['folio','sign','teal','hover','slot']){
  const canvas=document.createElement('canvas')
  canvas.width=canvas.height=48
  const ctx=canvas.getContext('2d'),dark='#42263d',gold='#f8b94e',hi='#fff2ac',brown='#965034'
  function rect(x,y,w,h,color){ctx.fillStyle=color;ctx.fillRect(x,y,w,h)}
  function border(i,c,k=1){
   rect(i+k,i,48-2*(i+k),48-2*i,c)
   rect(i,i+k,48-2*i,48-2*(i+k),c)
  }
  if(mode==='slot'){
   border(0,'#895044',5);border(2,'#ffdc83',4);border(4,'#bc7b4f',4);border(6,'#f6c884',3);border(8,'#ffdfa2',3)
  }else if(mode==='folio'){
   border(0,dark,3);border(1,'#773c39',2);border(2,'#c87846',2);border(3,'#703a33');border(4,'#f0b869');border(5,'#9c5638')
   border(6,'#ffe5a1');border(7,'#d89551');border(8,'#fff0ca')
   for(let i=0;i<4;i++){
    rect(0,3,8,2,dark);rect(3,0,2,8,dark)
    rect(1,3,7,1,gold);rect(3,1,1,7,hi)
    rect(2,2,6,6,brown);rect(3,3,6,4,gold);rect(3,3,4,6,gold);rect(2,2,4,1,hi);rect(2,2,1,4,hi)
    rect(4,4,3,3,dark);rect(4,4,2,2,'#23a291');rect(4,4,1,1,hi)
    ctx.translate(48,0);ctx.rotate(Math.PI/2)
   }
  }else{
   const active=mode==='teal',hover=mode==='hover'
   border(0,dark,4);border(1,'#7b3d34',3);border(2,'#b75f37',2);border(3,active?'#fdbd49':'#edaa54',2)
   border(4,active?'#29334a':'#904431',1);border(5,active?'#07464a':'#f9c371')
   border(6,active?'#126462':hover?'#ffdd82':'#fff0c5')
   rect(5,2,38,1,hi);rect(6,5,36,1,active?'#4aa888':'#fffae4')
   for(const x of [3,42])for(const y of [3,42]){
    rect(x-1,y,5,3,dark);rect(x,y-1,3,5,dark);rect(x,y,3,3,gold);rect(x,y,2,1,hi);rect(x+1,y+2,2,1,brown)
   }
  }
  result['assets/ui/naru/'+mode+'.png']=canvas.toDataURL()
 }
 return result
}

;
function settlementSprites() {
  const result = {};
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 144;
  const ctx = canvas.getContext('2d');
  ctx.scale(3, 3);
  const ink = '#452c42', deep = '#724152', wood = '#ae6151', tan = '#dc9160';
  const shade = '#c48c80', plaster = '#ffdaa3', light = '#fff5cc', gold = '#ffc34d';
  const red = ['#933751','#e85348','#ff9860'];
  const ocean = ['#354677','#398ba7','#81e3dd'];
  const violet = ['#5e3976','#9d62af','#f09ad3'];
  const amber = ['#a44334','#ef8434','#ffda65'];
  function r(x,y,w,h,c=ink) {
    ctx.fillStyle = c;
    ctx.fillRect(x,y,w,h);
  }
  function box(x,y,w,h,c) {
    r(x,y,w,h);
    r(x+1,y+1,w-2,h-2,c);
  }
  function finish(path) {
    result['assets/map/'+path+'.png'] = canvas.toDataURL();
    ctx.clearRect(0,0,48,48);
  }
  function ground(a) {
    r(24-a,34,2*a,3,'#47304466');
    r(28-a,37,2*a-8,2,'#47304455');
  }
  function pine(x,y,h) {
    r(x-1,y-3,3,4,deep);
    for (let i=0;i<h;i++) {
      const a = Math.floor(i*4/h);
      r(x-a,y-h-1+i,a*2+1,2,'#334452');
      if (a) r(x-a+1,y-h+i,a*2-1,1,i%4===0?'#30736a':'#46976c');
      if (a>1) r(x-a+1,y-h+i,1,1,'#a0d765');
    }
  }
  function flag(x,y) {
    r(x,y,1,8);
    r(x,y,7,4);
    r(x+1,y+1,5,2,red[1]);
    r(x+1,y+1,2,1,gold);
    r(x+5,y+2,3,2,red[0]);
    r(x,y-1,1,1,gold);
  }
  function roof(x,y,a,h,palette) {
    const [dark,mid,bright] = palette;
    for (let i=0;i<h;i++) {
      const b = Math.floor((a-1)*i/(h-1))+1;
      r(x-b,y-h+i,b*2+1,2);
      if (!i) continue;
      r(x-b+1,y-h+i,b*2-1,1,dark);
      r(x-b+1,y-h+i,b,1,mid);
      if (b>=2) r(x-b+1,y-h+i,Math.min(2,b-1),1,bright);
      if (b>=4 && i%3===1) r(x-1,y-h+i,3,1,mid);
    }
    r(x-a-1,y,a*2+3,1);
    r(x-a+1,y-1,a*2-1,1,dark);
    r(x-a+1,y-1,a-1,1,mid);
  }
  function wall(x,y,a,h) {
    box(x-a,y-h,2*a+1,h+1,shade);
    r(x-a+1,y-h+2,a+1,h-3,plaster);
    r(x-a+1,y-h+2,1,h-3,light);
    r(x-a+1,y-1,2*a-1,1,wood);
    if(h>9) {
      r(x+a-2,y-3,2,1,plaster);
      r(x-a+1,y-6,2,1,shade);
    }
  }
  function tower(x,y,a,h,p,spire=a+3) {
    wall(x,y,a,h);
    r(x-1,y-h+3,2,4);
    r(x-1,y-h+5,1,2,gold);
    roof(x,y-h,a+1,spire,p);
    r(x,y-h-spire-2,1,2,deep);
    r(x,y-h-spire-2,1,1,gold);
  }
  function hall(x,y,a,h,p) {
    wall(x,y,a,h);
    r(x-3,y-5,7,5,deep);
    r(x-2,y-6,5,7);
    r(x-1,y-5,3,5,wood);
    r(x-1,y-5,1,5,tan);
    r(x+1,y-3,1,1,gold);
    for (const dx of [-a+2,a-3]) {
      r(x+dx,y-h+3,2,3);
      r(x+dx,y-h+4,1,2,gold);
    }
    roof(x,y-h,a+1,a,p);
    box(x-2,y-h-4,5,5,plaster);
    r(x-1,y-h-3,3,3,deep);
    r(x-1,y-h-3,2,2,gold);
    r(x-1,y-h-3,1,1,light);
  }

  ground(16);
  pine(10,34,10);
  pine(38,34,13);
  tower(29,34,5,15,amber,7);
  hall(19,36,7,8,red);
  // Four wooden sails with canvas on the trailing edge.
  for (const sx of [-1,1]) for (const sy of [-1,1]) {
    for (let i=1;i<=7;i++) {
      const x=29+sx*i, y=19+sy*i;
      r(x-1,y-1,3,3);
      if(i>=3) r(x-1+sx,y-1-sy,3,3);
    }
    for (let i=1;i<=7;i++) {
      const x=29+sx*i, y=19+sy*i;
      r(x,y,1,1,tan);
      if(i>=3) r(x+sx,y-sy,1,1,light);
    }
  }
  box(27,17,5,5,wood);
  r(28,18,2,2,gold);
  finish('towns/village');

  ground(20);
  pine(6,34,10);
  pine(42,34,12);
  flag(24,4);
  tower(24,32,6,13,red,9);
  tower(12,34,5,9,red,7);
  tower(36,34,5,9,red,7);
  hall(24,37,8,9,red);
  finish('towns/city');

  ground(20);
  flag(32,3);
  wall(32,34,5,16);
  r(28,21,9,3,red[0]);
  r(28,21,6,3,red[1]);
  r(28,27,9,3,red[0]);
  r(28,27,6,3,red[1]);
  box(28,11,9,8,gold);
  r(29,12,3,6,light);
  r(31,12,1,6,wood);
  r(34,12,1,6,wood);
  box(25,17,15,3,tan);
  roof(32,12,5,4,ocean);
  tower(13,34,6,11,ocean,8);
  hall(22,36,7,8,ocean);
  r(30,34,13,2,deep);
  for(const x of [32,39]) box(x,31,3,6,tan);
  r(31,37,8,1,'#baffff');
  finish('towns/region');

  ground(21);
  flag(24,2);
  tower(24,30,7,12,violet,11);
  for (const x of [10,38]) {
    tower(x,35,5,13,violet,10);
    r(x-4,30,9,2,deep);
    r(x-4,30,6,1,gold);
  }
  hall(24,37,9,10,violet);
  finish('towns/nation');

  ground(22);
  flag(24,2);
  tower(24,29,7,13,amber,9);
  for (const x of [13,35]) tower(x,30,4,12,amber,8);
  wall(24,36,19,10);
  for(let x=6;x<44;x+=4) box(x,24,4,4,plaster);
  for (const x of [8,40]) tower(x,36,4,10,amber,7);
  hall(24,37,8,10,amber);
  finish('towns/continent');

  ground(21);
  // A chestnut pony pulling a canvas-covered wagon.
  for(const x of [30,36]) box(x,29,4,7,wood);
  box(26,23,14,9,wood);
  box(33,17,7,11,tan);
  box(35,16,9,9,tan);
  box(41,20,5,5,plaster);
  r(34,14,3,5);
  r(35,15,1,3,tan);
  r(32,17,3,7,deep);
  r(31,19,2,4);
  r(39,18,2,3);
  r(39,18,1,1,light);
  r(34,25,5,2,red[1]);
  r(33,26,2,3,gold);
  r(20,28,15,2);
  r(21,28,12,1,tan);
  box(3,24,23,8,wood);
  r(4,26,21,2,tan);
  r(4,28,21,1,deep);
  for(let i=0;i<14;i++) {
    const a=[6,4,2,1,1,0][i]||0;
    r(3+a,12+i,23-2*a,1);
    if(i) {
      r(4+a,12+i,21-2*a,1,plaster);
      r(4+a,12+i,13-a,1,light);
      r(15+a,12+i,10-2*a,1,tan);
      if(i>=3) r(17+a,12+i,7-2*a,1,deep);
      r(9+a,12+i,2,1,red[1]);
    }
  }
  r(4,24,20,1,tan);
  for (const x of [8,21]) {
    r(x-3,28,7,9);
    r(x-4,29,9,7);
    box(x-3,29,7,7,tan);
    box(x-2,30,5,5,wood);
    r(x-1,31,2,2,gold);
  }
  finish('caravans/cart');

  flag(23,6);
  r(22,11,3,23);
  r(23,12,1,21,tan);
  for(let i=0;i<17;i++) {
    const width = 1+Math.floor(i*0.93);
    r(22-width,13+i,width,1);
    r(25,13+i,width,1);
    if(width>2 && i<16) {
      r(23-width,13+i,width-2,1,light);
      r(26,13+i,width-2,1,plaster);
      r(26,13+i,Math.ceil((width-2)*0.6),1,light);
    }
  }
  for(let i=-3;i<=3;i++) {
    const a=3-Math.abs(i);
    r(16-a,24+i,a*2+1,1,red[1]);
  }
  r(15,23,2,2,gold);
  for(let i=0;i<9;i++) {
    const a=[0,0,1,2,2,3,4,6,8][i];
    r(5+a,31+i,38-2*a,1);
    if(i>0 && i<8) r(7+a,31+i,34-2*a,1,[ink,gold,deep,wood,wood,wood,tan,deep][i]);
  }
  for(let x=13;x<=34;x+=5) r(x,34,2,2);
  r(5,38,10,1,light);
  r(9,39,12,1,'#9af0ec');
  r(31,39,8,1,'#9af0ec');
  r(36,37,6,1,light);
  finish('caravans/boat');
  return result;
}


;
function landSprites(){
 const sprites={}
 function sprite(name,w,h,draw){
  const c=document.createElement('canvas');c.width=w;c.height=h
  const g=c.getContext('2d')
  function box(x,y,a,b,color){g.fillStyle='#'+color;g.fillRect(x,y,a,b)}
  draw(box)
  sprites['assets/map/details/'+name+'.png']=c.toDataURL()
 }
 const moss='79995c',ink='484358',shade='366863',mid='52916a',leaf='90be63',light='c9db74',wood='87514c',honey='dc934b',cream='ffe6a3'
 sprite('copse',32,24,b=>{
  function oak(x,y){
   b(x-5,y-1,12,2,moss);b(x-1,y-5,3,6,wood);b(x,y-5,1,4,honey)
   const crown=(dx,dy,w,h,t)=>{b(x+dx+1,y+dy,w-2,h,t);b(x+dx,y+dy+1,w,h-2,t)}
   crown(-5,-12,11,10,shade);crown(-3,-15,7,6,shade);crown(-6,-9,13,5,shade)
   crown(-4,-12,9,8,mid);crown(-2,-14,5,6,leaf);crown(-5,-10,6,5,leaf)
   b(x-1,y-14,2,1,light);b(x-4,y-10,3,1,light);b(x+2,y-9,2,2,leaf);b(x-2,y-6,1,1,light)
  }
  oak(15,15);oak(6,21);oak(24,19)
 })
 sprite('orchard',29,21,b=>{
  for(const [x,y] of [[6,4],[16,3],[24,10],[11,13]]){
   b(x-4,y+4,9,2,moss);b(x,y,1,6,wood);b(x-3,y-2,7,6,shade);b(x-4,y-1,9,4,shade)
   b(x-2,y-3,5,6,mid);b(x-3,y-1,4,3,leaf);b(x-2,y-2,4,1,light)
   b(x-2,y,2,2,'e36a42');b(x+1,y+1,2,2,'b65345');b(x-2,y,1,1,cream)
  }
 })
 sprite('wheatland',38,24,b=>{
  for(let j=0;j<2;j++)for(let i=0;i<2;i++){
   const x=2+i*17,y=2+j*10
   b(x,y,16,9,'b47856');b(x+1,y,14,8,'e7ad4e')
   for(let k=0;k<4;k++){
    b(x+1,y+2*k,14,1,j===i?'f9d870':'ecc25a')
    for(let v=0;v<3;v++)b(x+1+(k*3+v*5)%13,y+2*k,1,1,cream)
   }
  }
  for(const x of [0,24]){
   b(x,21,13,1,wood);b(x,20,13,1,honey)
   for(const k of [0,6,12]){b(x+k,19,1,4,wood);b(x+k,19,1,1,cream)}
  }
 })
 sprite('pier',24,15,b=>{
  b(1,5,22,7,'42798b');b(0,4,22,6,wood)
  for(let i=0;i<7;i++){b(i*3+1,4,2,5,'dc9958');b(i*3+1,4,2,1,cream)}
  for(const x of [1,10,19])for(const y of [1,8]){
   b(x,y,2,5,'674349');b(x,y,2,1,cream);b(x,y+1,1,2,honey)
  }
  b(5,13,4,1,'b1e7de');b(16,14,4,1,'b1e7de')
 })
 sprite('reef',22,12,b=>{
  for(const [x,y,w] of [[2,4,8],[11,7,5],[16,3,4]]){
   b(x-1,y+2,w+2,1,'43869a');b(x,y,w,2,'51617c');b(x+1,y-2,w-2,3,'847990');b(x+1,y-2,w-3,1,'e7bb99')
   b(x-2,y+3,4,1,'d1f3e7')
  }
 })
 sprite('flowers',14,8,b=>{
  for(const [x,y,color] of [[1,3,cream],[5,1,'fffce1'],[9,4,'f29979'],[12,2,cream]]){
   b(x,y,1,3,'669765');b(x-1,y,2,1,color);b(x-1,y+2,1,1,leaf)
  }
 })
 sprite('beacon',15,24,b=>{
  b(0,21,15,2,moss);b(3,11,9,11,ink);b(4,11,7,10,'cc875a');b(4,11,4,10,'ffdd98')
  b(6,14,2,4,ink);b(6,14,1,2,'829fab')
  b(2,7,11,6,ink);b(3,7,9,4,honey);b(4,8,7,2,cream)
  for(let j=0;j<7;j++){b(7-j,j+1,j*2+1,1,ink);if(j>0)b(8-j,j+1,j*2-1,1,'b34d46');if(j>1)b(8-j,j+1,j-1,1,'ed8351')}
 })
 return sprites
}
function paintLand(ctx,details){
 ctx.imageSmoothingEnabled=false
 const groups={
  wheatland:[[91,101],[120,106],[97,125],[53,170],[32,150]],
  orchard:[[136,119],[87,186],[322,72],[353,117]],
  copse:[[40,70],[161,128],[175,140],[145,145],[233,65],[251,74],[318,144],[335,154],[37,198],[115,197],[401,94]],
  pier:[[194,202],[368,204]],
  reef:[[241,218],[343,217],[404,215]],
  beacon:[[233,112],[373,89]],
  flowers:[[51,121],[91,55],[119,91],[189,119],[270,141],[289,126],[364,101],[117,180],[22,136],[83,135],[164,177],[222,154],[251,147],[396,126],[206,55],[118,67],[291,163],[22,202],[423,171]]
 }
 for(const [name,list] of Object.entries(groups)){
  const img=details[name]
  for(const [i,[x,y]] of list.entries()){
   const scale=['pier','reef','flowers'].includes(name)?4:name==='copse'&&i%3===1?2:3
   ctx.save()
   ctx.translate(x*4,y*4)
   if(i%2)ctx.scale(-1,1)
   ctx.drawImage(img,-Math.floor(img.width/2)*scale,-Math.floor(img.height/2)*scale,img.width*scale,img.height*scale)
   ctx.restore()
  }
 }
}



const artwork={...goodsSprites(),...iconSprites(),...settlementSprites(),...landSprites(),...frameSprites()}
Object.assign(files,artwork)
for(const n of ['folio','slot','sign','teal','hover'])document.documentElement.style.setProperty('--'+n,'url('+artwork['assets/ui/naru/'+n+'.png']+')')