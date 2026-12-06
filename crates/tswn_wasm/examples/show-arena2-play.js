import { renderPlayers, statsPanelHtml, buildFrameRows } from "./show-render.js?v=20261203-weapon-delta";
import { buildIconClassCss } from "./show-utils.js?v=20261119-id-prefix";
import { buildPlayerDetailHtml } from "./show-detail.js?v=20261203-weapon-delta";
import { arena2States, arena2Frame, arena2Weather } from "./show-arena2-view.js?v=20261203-six-skills";
import { parseArena2ScoreInput, startArena2ScoreWorker, scoreCheckpointHtml } from "./show-arena2-score.js?v=20261206-arena2-score";

/** 复用原版输入、状态表和结构化日志，2.0只拥有独立战斗状态。 */
export function createArena2Workspace({host,loadApi,input,inputPanel,inputStatus,start,pause,normal,fast,turbo,refresh}) {
  const status=host.querySelector("#arena2Status"), members=host.querySelector("#arena2Members"), log=host.querySelector("#arena2Log");
  const stats=host.querySelector("#arena2Stats"), meta=host.querySelector("#arena2Meta");
  const iconStyle=host.querySelector("#arena2Icons");
  const detail=host.querySelector("#arena2Detail"), detailContent=host.querySelector("#arena2DetailContent");
  host.querySelector("#arena2CloseDetail").addEventListener("click",()=>{detail.hidden=true;});
  members.addEventListener("click",event=>{
    const button=event.target.closest("[data-player-detail-id]");if(!button)return;
    const state=states[Number(button.dataset.playerDetailId)];if(!state)return;
    stop();detailContent.innerHTML=buildPlayerDetailHtml(state,state,false);detail.hidden=false;
  });
  let states=[],players=[],playersById=new Map();
  const controls=[start,pause,normal,fast,turbo,refresh];
  let saved=null, input2=null, session=null,timer=null,token=0,visible=false,playing=false,speed="normal",catalog=[],lastWeather=null,lastRaw=null;
  let scoreStop=null, scoring=false;
  function syncControls(){
    if(!visible)return;
    if(scoring){
      for(const b of [pause,normal,fast,turbo])b.disabled=true;
      refresh.disabled=false;
      pause.classList.remove("is-paused");
      pause.setAttribute("aria-label","暂停");
      return;
    }
    const done=!session||session.is_done();
    for(const b of [pause,normal,fast,turbo])b.disabled=done;
    refresh.disabled=!(session||lastRaw);
    pause.classList.toggle("is-paused",!playing);
    pause.setAttribute("aria-label",playing?"暂停":"继续");
  }
  function message(text){status.textContent=text;if(visible)inputStatus.textContent=text;}
  function stopTimer(){if(timer!==null)clearTimeout(timer);timer=null;}
  function stop(){playing=false;stopTimer();syncControls();}
  function stopScore(){scoring=false;if(scoreStop){const stopWorker=scoreStop;scoreStop=null;stopWorker();}syncControls();}
  function release(){stopScore();stop();session?.free();session=null;}
  function render(snapshot,previous=states) {
    states=arena2States(snapshot);
    renderPlayers(players,states,previous.length?previous:states,null,members,playersById,{showMp:false,showSp:false});
    stats.innerHTML=statsPanelHtml(states);stats.hidden=!states.length;
  }
  function appendFrame(frame){
    const view=arena2Frame(frame,states,catalog,frame.weather!==lastWeather);
    for(const chunk of buildFrameRows(view,frame.round,states,playersById)){
      const target=chunk.target==='battleRows'?log:chunk.target==='frameBody'?log.lastElementChild?.querySelector('.frame-body'):log.lastElementChild?.querySelector('.frame-body')?.lastElementChild;
      target?.insertAdjacentHTML('beforeend',chunk.html);
    }
    lastWeather=frame.weather;render(frame.snapshot);
  }

  function pump(generation){
    if(!visible||!playing||!session||generation!==token)return;
    try {
      for(let i=0;i<(speed==="turbo"?20:speed==="fast"?4:1);i++){
        const frame=session.step();
        if(!frame){stop();syncControls();message("2.0战斗已结束。");return;}
        appendFrame(frame);message("第"+frame.round+"回合 · "+arena2Weather(frame.weather).name+" · 无MP/SP");
        if(frame.done){
          stop();syncControls();
          const result=frame.truncated?"已达到回合上限，未分胜负":frame.winner_team===null?"本局结束":"第"+(frame.winner_team+1)+"队获胜";
          message(result+" · 共"+frame.round+"回合");log.scrollTop=log.scrollHeight;return;
        }
      }
      log.scrollTop=log.scrollHeight;
      timer=setTimeout(()=>pump(generation),speed==="turbo"?0:speed==="fast"?40:160);
    }catch(error){stop();message(String(error?.message??error));}
  }
  /** 固定评分在后台 Worker 中跑完 1000/10000 两个检查点；离开或重启会终止旧任务。 */
  function beginScore(parsed, raw){
    const generation=++token;
    release();
    start.disabled=true;lastRaw=raw;scoring=true;
    message("正在准备2.0评分…");
    inputPanel.hidden=true;
    states=[];players=[];playersById=new Map();
    members.innerHTML='<div class="welcome"><strong>固定 10000 场实力评分。</strong>后台计算完成后显示实力评分与技能频率。</div>';
    stats.hidden=true;stats.innerHTML="";
    log.replaceChildren();
    meta.textContent=(parsed.enhanced?"强化":"普通")+"陪测 · 只统计受测名字的动作";
    syncControls();
    try{
      scoreStop=startArena2ScoreWorker({input:parsed.input,enhanced:parsed.enhanced},{
        onCheckpoint(progress){
          if(generation!==token||!visible)return;
          log.innerHTML=scoreCheckpointHtml(progress);
          message("2.0评分 · "+progress.completed.toLocaleString()+" / "+progress.total.toLocaleString()+" 场"+(progress.done?" · 实力评分 "+progress.score.toFixed(2):""));
          if(progress.done){scoreStop=null;scoring=false;start.disabled=false;syncControls();}
        },
        onError(error){
          if(generation!==token)return;
          scoreStop=null;scoring=false;start.disabled=false;message(String(error));syncControls();
        }
      });
    }catch(error){scoreStop=null;scoring=false;start.disabled=false;message(String(error?.message??error));syncControls();}
  }
  async function begin(){
    const raw=input.value.trim();
    if(!raw){message("请输入至少两个名字。");input.focus();return;}
    let scoreInput;
    try{scoreInput=parseArena2ScoreInput(raw);}catch(error){message(String(error?.message??error));return;}
    if(scoreInput){beginScore(scoreInput,raw);return;}
    const generation=++token;release();start.disabled=true;message("正在准备2.0战斗…");
    try{
      const api=await loadApi();if(generation!==token||!visible)return;
      if(typeof api.Arena2Battle!=="function"||typeof api.Arena2Battle.prototype.step!=="function")throw new Error("请刷新页面以加载2.0引擎。");
      session=new api.Arena2Battle(raw,"",10000);catalog=api.arena2_skill_catalog();lastRaw=raw;
      const snapshot=session.snapshot();
      players=arena2States(snapshot).map((state,id)=>({...state,icon_png_base64:api.arena2_name_icon(snapshot.members[id].character.raw)}));
      playersById=new Map(players.map(player=>[player.id,player]));iconStyle.textContent=buildIconClassCss(players);
      states=[];members.replaceChildren();delete members.dataset.playerLayoutKey;
      members.dataset.seedLine=raw.split(/\r?\n/).find(line=>line.startsWith("seed:"))?.slice(5)??"";
      render(snapshot);log.replaceChildren();lastWeather=undefined;detail.hidden=true;
      meta.textContent="主动技能按名字熟练度发动；暴雨期间禁用。";
      inputPanel.hidden=true;playing=true;speed="normal";syncControls();pump(generation);
    }catch(error){release();inputPanel.hidden=false;message(String(error?.message??error));}
    finally{if(generation===token)start.disabled=false;}
  }
  return {
    enter(){
      saved={value:input.value,hidden:inputPanel.hidden,status:inputStatus.textContent,controls:controls.map(b=>[b,b.disabled,b.getAttribute("aria-label"),b.classList.contains("is-paused")])};
      visible=true;host.hidden=false;if(input2!==null)input.value=input2;inputPanel.hidden=false;syncControls();
      setTimeout(()=>{if(visible)input.focus();},0);
    },
    leave(){
      input2=input.value;token++;stopScore();stop();visible=false;host.hidden=true;
      if(saved){input.value=saved.value;inputPanel.hidden=saved.hidden;inputStatus.textContent=saved.status;
        for(const [b,disabled,label,paused]of saved.controls){b.disabled=disabled;if(label===null)b.removeAttribute("aria-label");else b.setAttribute("aria-label",label);b.classList.toggle("is-paused",paused);}}
      saved=null;
    },
    edit(){stopScore();stop();inputPanel.hidden=false;setTimeout(()=>input.focus(),0);},
    closeInput(){inputPanel.hidden=true;},
    togglePause(){if(scoring)return;if(playing)stop();else if(session&&!session.is_done()){playing=true;syncControls();pump(token);}},
    setSpeed(value){if(scoring)return;speed=value;stopTimer();if(session&&!session.is_done()){playing=true;syncControls();pump(token);}},
    restart(){if(lastRaw){input.value=lastRaw;void begin();}else this.edit();},
    dispose(){token++;visible=false;release();},
    start:begin,
  };
}
