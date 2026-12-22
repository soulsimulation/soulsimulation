// Preserve canvas-only video on success or interruption. Never include the recorder sidecar.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { constants,copyFileSync,createReadStream,existsSync,lstatSync,mkdirSync,realpathSync,writeFileSync } from 'node:fs';
import { join,resolve,sep } from 'node:path';
import assert from 'node:assert/strict';

async function retain(){
  const dir=resolve(process.argv[2]);
  assert(dir.startsWith(join(realpathSync(process.env.STAGE_CHECKOUT),'.local')+sep));
  assert.equal(realpathSync(dir),dir);
  const out=join(dir,'canvas');
  mkdirSync(out,{mode:0o700});
  const rows={};
  for(const ext of ['mp4','webm']){
    const file=join(dir,'film','take.'+ext);
    if(!existsSync(file))continue;
    try {
      assert(lstatSync(file).isFile()&&realpathSync(file)===file);
      const data=JSON.parse(execFileSync('ffprobe',['-v','error','-show_streams','-show_format','-show_chapters','-of','json',file],{stdio:['ignore','pipe','pipe'],timeout:30000}));
      const [s]=data.streams;
      assert.equal(data.streams.length,1);
      assert.equal(s.codec_type,'video');
      assert(['vp8','vp9','av1','h264'].includes(s.codec_name));
      assert.equal(s.width,1280);assert.equal(s.height,720);
      assert.equal(data.chapters.length,0);
      assert(!s.disposition.attached_pic);
      assert(!s.side_data_list?.length);
      for(const tags of [s.tags,data.format.tags]){
        for(const [key,v] of Object.entries(tags??{})){
          assert(/^(language|handler_name|vendor_id|encoder|major_brand|minor_version|compatible_brands|creation_time|duration)$/i.test(key));
          assert(/^(?:VideoHandler|und|eng|isom|isomiso2avc1mp41|Chrome|\[0\]{1}(?:\[0\]){3}|Lav[cf][0-9. ]+(?:libx264)?|\d{4}-\d\d-\d\dT[0-9:.]+Z|[0-9:.]+)$/.test(v));
        }
      }
      const first=JSON.parse(execFileSync('ffprobe',['-v','error','-read_intervals','%+#16','-show_entries','frame=width,height','-of','json',file],{stdio:['ignore','pipe','pipe'],timeout:30000}));
      assert(first.frames.some(f=>f.width===1280&&f.height===720));
      const digest=createHash('sha256');
      for await(const b of createReadStream(file))digest.update(b);
      copyFileSync(file,join(out,'take.'+ext),constants.COPYFILE_EXCL);
      rows[ext]={video:s.codec_name,decoded:first.frames.length,bytes:lstatSync(file).size,sha256:digest.digest('hex')};
    } catch { rows[ext]={withheld:true}; }
  }
  writeFileSync(join(out,'manifest.json'),JSON.stringify(rows,null,2)+'\n',{flag:'wx'});
  console.log(JSON.stringify(rows));
  if(!rows.mp4?.decoded)process.exitCode=1;
}
retain().catch(()=>{console.error('Canvas validation unavailable');process.exitCode=1;});
