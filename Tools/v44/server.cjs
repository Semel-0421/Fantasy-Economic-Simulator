const http=require('node:http'),fs=require('node:fs'),path=require('node:path')
const types={html:'text/html',js:'text/javascript',css:'text/css',png:'image/png',wasm:'application/wasm',csv:'text/plain',ron:'text/plain',ogg:'audio/ogg',wav:'audio/wav'}
const port=47644,url='http://127.0.0.1:'+port+'/'
http.createServer((req,res)=>{
 const file=req.url.split('?')[0].slice(1)||'index.html'
 const type=types[path.extname(file).slice(1)]
 if(!type||!/^[-\w./]+$/.test(file)||file.includes('..')||req.headers.host!=='127.0.0.1:'+port){res.writeHead(404);res.end();return}
 fs.readFile(path.join(__dirname,file),(e,data)=>{
  res.writeHead(e?404:200,{'Content-Type':type,'Cache-Control':'no-cache'})
  res.end(e?'':data)
 })
}).listen(port,'127.0.0.1',()=>{
 console.log(url)
 if(!process.argv.includes('--test'))require('node:child_process').execFile('rundll32.exe',['url.dll,FileProtocolHandler',url])
})
