const test=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm');
const source=require('fs').readFileSync(require.resolve('../assets/dashboard.js'),'utf8');
const importer=source.slice(source.indexOf(' const photoStats='),source.indexOf(" $('photo-file').addEventListener"));
function setup(w,h,fail=''){
 const log=[];
 const window={};
 const ctx={fillRect(){},drawImage(){log.push('draw');if(fail==='draw')throw Error('draw')}};
 const api=vm.runInNewContext(importer+';({photoTarget,importPhoto})',{
  window,performance,URL:{createObjectURL(){log.push('url');return 'blob:test'},revokeObjectURL(){log.push('revoke')}},
  Image:class{naturalWidth=w;naturalHeight=h;set src(v){this.onload?.()}async decode(){log.push('decode')}},
  document:{createElement(){return {getContext:()=>ctx,toDataURL:()=> 'data:image/jpeg;base64,abc'}}},
  async createImageBitmap(file,opts){log.push('bitmap');if(fail==='bitmap')throw Error();return {close(){log.push('close')}}}
 });
 return {...api,log,stats:window.photoImportDiagnostics};
}
for(const [w,h,x,y] of [[1920,1080,512,288],[4000,3000,512,384],[3000,4000,384,512],[512,512,512,512],[100,100,100,100],[6000,4000,512,341],[5000,4000,512,410],[6000,2000,512,171],[4999,4800,512,492],[1,20000,1,512]]){
 test(w+'x'+h,()=>{const t=setup(w,h).photoTarget(w,h);assert.deepEqual([t.resizeWidth,t.resizeHeight],[x,y])});
}
const png={type:'image/png',size:1024};
test('reject >24MP before resize',async()=>{const a=setup(6001,4000);await assert.rejects(a.importPhoto(png));assert.deepEqual(a.log,['url','revoke']);assert.equal(a.stats.image_import_rejected_size_count,1)});
test('file limits before URL',async()=>{const a=setup(1,1);for(const [type,n] of [['image/jpeg',8],['image/gif',50]])await assert.rejects(a.importPhoto({type,size:n*1048576+1}));assert.deepEqual(a.log,[]);assert.equal(a.stats.image_import_rejected_file_size_count,2)});
test('bitmap fallback',async()=>{const a=setup(4000,3000,'bitmap');await a.importPhoto(png);assert.deepEqual(a.log,['url','bitmap','decode','draw','revoke']);assert.equal(a.stats.image_import_fallback_count,1)});
test('release on draw error',async()=>{const a=setup(1,1,'draw');await assert.rejects(a.importPhoto(png));assert.deepEqual(a.log.slice(-2),['close','revoke'])});
test('successful bitmap',async()=>{const a=setup(1,1);await a.importPhoto(png);assert.deepEqual(a.log,['url','bitmap','draw','close','revoke'])});
test('JPEG direct draw',async()=>{const a=setup(6000,4000);await a.importPhoto({...png,type:'image/jpeg'});assert.deepEqual(a.log,['url','draw','revoke'])});
