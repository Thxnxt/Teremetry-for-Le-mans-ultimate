function fields(row:string,sep:string){
  const out:string[]=[];
  let field="",quoted=false;
  for(let i=0;i<row.length;i++){
    const c=row[i];
    if(c==='"'){
      if(quoted && row[i+1]==='"'){field+='"';i++}
      else quoted=!quoted;
    }else if(c===sep && !quoted){out.push(field.trim());field=""}
    else field+=c;
  }
  if(quoted)throw Error("Malformed quoted CSV field");
  out.push(field.trim());
  return out;
}

export function parsePresentMon(text:string){
  const lines=text.trim().split(/\r?\n/);
  const first=lines.shift()??"";
  const sep=first.includes(";")?";":first.includes("\t")?"\t":",";
  const headers=fields(first,sep).map(h=>h.toLowerCase().replace(/[^a-z0-9]/g,""));
  const column=["msbetweenpresents","frametime","frametimems","msbetweendisplaychange","displayedtime"].find(h=>headers.includes(h));
  if(!column)throw Error("Unsupported CSV header. Expected MsBetweenPresents or FrameTime in milliseconds.");
  const index=headers.indexOf(column);
  const identifiers=["application","processid","swapchainaddress"].map(h=>headers.indexOf(h)).filter(i=>i>=0);
  let stream:string|undefined;
  const ms:number[]=[];
  let rejected=0;
  for(const line of lines){
    if(!line.trim())continue;
    const cells=fields(line,sep);
    const n=Number(sep===","?cells[index]:cells[index]?.replace(",","."));
    if(!Number.isFinite(n) || n<=0 || cells.length!==headers.length){rejected++;continue}
    const key=identifiers.map(i=>cells[i]).join(" / ");
    if(stream!==undefined && key!==stream)throw Error("Multiple processes or swap chains. Filter the CSV to one LMU stream first.");
    stream=key;
    ms.push(n);
  }
  if(!ms.length)throw Error("No valid positive frame times found.");
  ms.sort((a,b)=>a-b);
  const n=ms.length;
  const fps=(fraction:number)=>{
    const count=Math.ceil(n*fraction);
    let sum=0;
    for(let i=n-count;i<n;i++)sum+=ms[i];
    return 1000*count/sum;
  };
  return {column,stream:stream||"N/A (no stream ID)",frames:n,rejected,averageFps:fps(1),
    low1:fps(.01),low01:fps(.001),p95Ms:ms[Math.ceil(.95*n)-1],p99Ms:ms[Math.ceil(.99*n)-1],
    warning:n<1000?"Small sample for 0.1% low":"Check the CSV time range matches this recording"};
}
