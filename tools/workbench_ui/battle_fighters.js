"use strict";
const BattleFighters = (() => {
  const assets = typeof module !== "undefined" ? require("./battle_assets.js") : BattleAssets;
  const animation = typeof module !== "undefined" ? require("./battle_animation.js") : BattleAnimation;
  const {appearance, profile} = assets;
  const pose = animation.pose;
  function drawFighter(ctx, f, x, y, frame) {
    const art = appearance(f.kind);
    const [name, body, accent] = profile(f.kind);
    const has = (trait) => art.traits.has(trait);
    const p = f.visualPose || pose(f, frame);
    const skin = art.skin;
    const outline = "#202534";
    const boots = art.boots;
    const model = art.model;
    const fills = new Map();
    function fill(color) {
      if (has('flat') || !/^#[0-9a-f]{6}$/i.test(color)) return color;
      if (!fills.has(color)) {
        const channels = [1,3,5].map(index => parseInt(color.slice(index,index+2),16));
        const shade = factor => '#' + channels.map(channel => Math.round(Math.min(255,channel*factor)).toString(16).padStart(2,'0')).join('');
        const gradient = ctx.createLinearGradient(-20,-65,25,0);
        gradient.addColorStop(0,shade(1.16));gradient.addColorStop(0.5,color);gradient.addColorStop(1,shade(0.78));
        fills.set(color,gradient);
      }
      return fills.get(color);
    }
    function ellipse(x, y, rx, ry, color) {
      ctx.beginPath(); ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
      ctx.fillStyle = fill(color); ctx.fill(); ctx.strokeStyle = has('flat') ? body : outline; ctx.lineWidth = 0.9; ctx.stroke();
    }
    // Small highlights and markings need to survive downscaling without a dark perimeter.
    function spot(x,y,rx,ry,color) {
      ctx.beginPath(); ctx.ellipse(x,y,rx,ry,0,0,Math.PI*2);
      ctx.fillStyle=color; ctx.fill();
    }
    function eye(x,y,w,h,color) {
      ellipse(x,y,w,h,"#172137");
      spot(x,y+h*0.32,w*0.81,h*0.56,color);
      spot(x-w*0.18,y-h*0.44,w*0.43,h*0.33,"#ffffff");
    }
    function poly(points, color) {
      ctx.beginPath(); points.forEach(([x, y], i) => i ? ctx.lineTo(x, y) : ctx.moveTo(x, y));
      ctx.closePath(); ctx.fillStyle = fill(color); ctx.fill(); ctx.strokeStyle = has('flat') ? body : outline; ctx.lineWidth = 0.9; ctx.stroke();
    }
    function box(x, y, w, h, color) {
      ctx.beginPath(); ctx.roundRect(x, y, w, h, has('block') ? 0 : Math.min(3,w/3)); ctx.fillStyle = fill(color); ctx.fill();
      ctx.strokeStyle = has('flat') ? body : outline; ctx.lineWidth = 0.9; ctx.stroke();
    }
    function limb(x, y, angle, color, glove = false) {
      ctx.save(); ctx.translate(x, y); ctx.rotate(angle); box(-3.5, 0, 7, 10, color);
      ctx.translate(0,9); ctx.rotate(p.attack ? -0.6 + p.swing * 0.7 : -0.2);
      box(-3,0,6,9,color);
      ellipse(0,10,(glove ? 6 : 4)*model.hands,4*model.hands,art.gloves || (glove ? "#f3f0e5" : skin)); ctx.restore();
    }
    const footLift = side => Math.max(0,side*p.lift);
    const height = assets.fighterMetrics(f).height;
    const silhouetteHeight = art.rig === "round" ? 48 : art.rig === "mouse" ? 76 : has("spiky") ? 69 : 62;
    const size = height / silhouetteHeight;
    ctx.save(); ctx.translate(x, y + p.bob * size);
    ctx.globalAlpha *= p.alpha;
    ctx.scale((Number.isFinite(f.facing) && f.facing < 0 ? -1 : 1) * p.sx, p.sy);
    ctx.rotate(p.lean);
    if (p.rotation) {ctx.translate(0,-height*0.5);ctx.rotate(p.rotation);ctx.translate(0,height*0.5);}
    ctx.scale(size * art.width, size);
    ctx.lineJoin = "round";
    if (has("shield")) {
      ctx.save();ctx.translate(-14,-27);ctx.rotate(-0.22);
      poly([[-10,-12],[0,-16],[10,-12],[9,4],[0,15],[-9,4]],"#ccd7e2");
      poly([[-8,-10],[0,-13],[8,-10],[7,3],[0,12],[-7,3]],"#254990");
      poly([[-6,-4],[0,-1],[6,-4],[0,7]],"#e34739");
      poly([[-4,-6],[0,-11],[4,-6]],"#ffda55");
      ctx.restore();
    }
    if (["Samus","Dark Samus","Mega Man"].includes(name)) {
      const mega=name === "Mega Man", dark=name === "Dark Samus";
      for(const side of [-1,1]) {
        ctx.save();ctx.translate(side*7,-23);ctx.rotate(side*p.stride/22);
        box(-5,0,10,21,mega?accent:body);ellipse(3,21,8,4,boots);ctx.restore();
        ellipse(side*13,-39,mega?7:10,mega?7:10,mega?accent:body);
      }
      poly([[-12,-42],[12,-42],[9,-19],[-9,-19]],body);
      if(!mega) {poly([[-12,-41],[12,-41],[9,-33],[-9,-33]],dark?accent:"#bd3b30");box(-8,-26,16,4,accent);}
      ellipse(0,-51,14,13,mega?accent:body);
      poly([[-10,-54],[12,-54],[8,-46],[-8,-47]],mega?skin:dark?"#53e4ec":"#7bd77f");
      if(mega) {box(-13,-57,5,17,body);box(9,-57,5,17,body);ellipse(4,-50,3,4,"#fff8ea");ellipse(5,-50,1.8,3,"#273344");}
      else {poly([[-10,-57],[-5,-61],[4,-59],[0,-55]],'#f9bd6b');box(-2,-61,4,9,dark?accent:'#c5442d');}
      ctx.save();ctx.translate(14,-38);ctx.rotate(p.arm);box(-6,1,12,21,mega?accent:dark?"#1a2e48":"#32816a");ellipse(0,23,7,4,"#182c35");ctx.restore();
      limb(-14,-37,-p.arm,body,true);
      if(dark) for(const [sx,sy] of [[-8,-39],[7,-28],[-12,-50],[12,-15]])ellipse(sx,sy,2,3,accent);
      ctx.restore();return;
    }
    if (name === "Mewtwo") {
      ctx.strokeStyle=accent;ctx.lineWidth=9;ctx.lineCap="round";ctx.beginPath();ctx.moveTo(-8,-16);ctx.bezierCurveTo(-32,-8,-44,-37,-30,-51);ctx.stroke();
      ellipse(0,-26,10,17,body);ellipse(3,-48,12,13,body);
      poly([[-9,-54],[-10,-65],[-3,-57]],body);poly([[7,-57],[13,-65],[13,-51]],body);
      ellipse(12,-44,7,5,body);poly([[2,-52],[12,-51],[8,-47]],'#744493');ellipse(7,-50,1,1,'#eee5ff');
      for(const side of [-1,1]) {ellipse(side*9-side*p.stride/2,-7-footLift(side),8,6,body);limb(side*10,-34,side*p.arm,body);}
      ctx.restore();return;
    }
    if (name === "Mr. Game & Watch") {
      ellipse(0,-24,12,18,body);ellipse(0,-48,12,12,body);ellipse(14,-47,8,4,body);
      box(-12,-60,24,5,body);box(-7,-65,14,7,body);
      for(const side of [-1,1]) {ctx.save();ctx.translate(side*7,-13);ctx.rotate(side*p.stride/18);box(-3,0,6,12,body);ellipse(3,12,8,3,body);ctx.restore();limb(side*12,-34,side*p.arm,body);}
      ctx.restore();return;
    }
    if (art.rig === "round") {
      const dedede=name === "King Dedede", meta=name === "Meta Knight", pac=name === "Pac-Man";
      const radius=dedede?25:21;
      const puff=name==="Jigglypuff";
      const footColor=art.colors.boots || accent;
      for(const side of [-1,1]) {
        ctx.save();ctx.translate(side*(11-p.stride/2),-5-footLift(side));ctx.rotate(side*-0.12);
        ellipse(0,0,(puff?8:11)*model.shoes,5,footColor);ctx.restore();
      }
      if(meta) {poly([[-12,-30],[-34,-52],[-29,-12],[-10,-6]],"#7765a1");poly([[12,-30],[34,-52],[29,-12],[10,-6]],"#7765a1");}
      ellipse(0,-25,radius,22,dedede?"#3b73aa":body);
      if(dedede) {poly([[-24,-40],[-28,-10],[-16,-9],[-10,-40]],body);poly([[14,-40],[26,-10],[17,-9],[10,-40]],body);ellipse(4,-22,17,18,"#efe0ab");box(-26,-10,52,6,"#f5ede0");ellipse(0,-46,24,5,"#f5ede0");ellipse(0,-50,19,9,body);}
      ctx.save();ctx.translate(18,-27);ctx.rotate(p.arm);ellipse(0,7,7,10,art.gloves||body);
      if(dedede) {
        ctx.save();ctx.rotate(0.82);
        box(-3,-30,6,40,"#99653c");box(-15,-44,30,22,"#aa683b");
        for(const x of [-14,10])box(x,-44,4,22,"#f1c85d");
        ellipse(0,-33,9,9,"#df493d");
        poly([[-7,-35],[-2,-35],[0,-40],[2,-35],[7,-35],[3,-32],[5,-27],[0,-30],[-5,-27],[-3,-32]],"#ffe58b");
        ctx.restore();
      }
      if(meta) {ctx.rotate(0.78);poly([[0,0],[5,0],[4,-38],[1,-44]],"#e8d99a");box(-5,-1,14,4,"#d3aa51");}
      ctx.restore();ellipse(-21,-25,7,9,art.gloves||body);
      if(dedede) {ellipse(-3,-38,5,7,"#f8f2df");ellipse(9,-38,5,7,"#f8f2df");ellipse(-1,-37,2,4,"#243447");ellipse(11,-37,2,4,"#243447");ellipse(13,-28,10,4,"#e0ac3a");}
      if(meta) {ellipse(2,-28,18,16,"#d8dce5");box(-12,-31,28,7,"#26304e");ellipse(-4,-28,3,2,"#ffdc65");ellipse(9,-28,3,2,"#ffdc65");poly([[-11,-24],[2,-14],[14,-24],[2,-20]],'#929db2');}
      else if(pac) {poly([[4,-26],[23,-38],[23,-13]],"#192132");ellipse(1,-34,2,4,"#192132");}
      else if(!dedede) {
        if (puff) {
          for(const side of [-1,1]) {
            ctx.save();ctx.scale(side,1);
            poly([[6,-44],[18,-54],[19,-36]],body);
            poly([[10,-44],[16,-50],[17,-40]],"#493447");
            ctx.restore();
          }
          ellipse(-1,-45,8,6,body);
          spot(-2,-43,5,4,"#df83a8");spot(-4,-44,4,3,body);
        }
        for(const ex of puff ? [-7,10] : [-4,7]) {
          if(puff)ellipse(ex,-30,6.7,7.7,"#fffafc");
          eye(ex,-30,puff?5.4:3.1,puff?6.7:7.5,art.colors.eyes);
        }
        for(const side of [-1,1])spot(1+side*12,-22,3.9,1.9,"#e56592");
        ctx.beginPath();ctx.moveTo(-1,-21);ctx.quadraticCurveTo(2,-17,5,-21);
        ctx.strokeStyle="#6d293f";ctx.lineWidth=1.3;ctx.stroke();
      }
      ctx.restore();return;
    }
    if (art.rig === 'clown') {
      ellipse(0,-15,28,18,'#f5eee1');ellipse(0,-30,27,5,accent);
      ellipse(-9,-15,5,6,'#252d3d');ellipse(9,-15,5,6,'#252d3d');ellipse(0,-5,10,4,'#e64a45');
      ellipse(-19,-2,8,5,'#e99a37');ellipse(19,-2,8,5,'#e99a37');
      ellipse(0,-41,12,12,body);ellipse(3,-53,13,12,body);ellipse(16,-48,12,7,'#f5db9f');
      ellipse(3,-59,4,6,'#fff8e3');ellipse(4,-58,2,4,'#26343d');
      poly([[-5,-62],[-8,-75],[0,-68],[5,-76],[10,-63]],'#da6d31');
      poly([[-11,-42],[12,-42],[9,-30],[-9,-30]],'#f7eee1');
      poly([[-6,-37],[-3,-33],[0,-37],[3,-33],[6,-37]],'#29344d');
      limb(-14,-42,-p.arm,body);limb(14,-42,p.arm,body);
      ctx.restore();return;
    }
    if (art.rig === "block") {
      for(const side of [-1,1]) {ctx.save();ctx.translate(side*6,-20);ctx.rotate(side*p.stride/20);box(-4,0,8,19,"#3e4489");ctx.restore();}
      box(-11,-40,22,22,body);box(-12,-62,24,22,"#ba8b67");box(-12,-62,24,6,accent);box(-12,-59,5,13,accent);
      box(-7,-52,4,3,"#dddfe6");box(4,-52,4,3,"#dddfe6");box(-4,-46,11,4,accent);
      limb(-14,-39,-p.arm,body);limb(14,-39,p.arm,body);ctx.restore();return;
    }
    if (["Bowser","Giga Bowser","King K. Rool","Charizard","Ridley","Yoshi"].includes(name)) {
      const bowser=/Bowser/.test(name), krool=name === "King K. Rool", yoshi=name === "Yoshi", dragon=["Charizard","Ridley"].includes(name);
      if(dragon) {poly([[-5,-41],[-39,-61],[-31,-18],[-9,-26]],accent);poly([[6,-42],[34,-62],[31,-18],[9,-27]],accent);}
      if(dragon)for(const side of [-1,1]) {
        ctx.save();ctx.scale(side,1);
        poly([[6,-39],[37,-63],[32,-18],[30,-48],[16,-26],[25,-49]],body);
        ctx.restore();
      }
      if(yoshi) for(let i=0;i<3;i++)ellipse(-8,-54+i*6,4,4,accent);
      if(bowser||yoshi) {ellipse(-10,-27,bowser?20:12,bowser?23:15,accent);if(bowser)for(let i=0;i<4;i++)poly([[-25,-43+i*10],[-35,-39+i*10],[-24,-34+i*10]],"#eee6cf");}
      if(krool)poly([[-12,-44],[-28,-8],[5,-8],[11,-43]],"#c43f39");
      if(!yoshi) {ctx.strokeStyle=body;ctx.lineWidth=7;ctx.beginPath();ctx.moveTo(-8,-12);ctx.quadraticCurveTo(-25,-7,-39,-20);ctx.stroke();}
      ellipse(0,-26,krool?22:bowser?23:yoshi?13:14,krool?24:bowser?22:20,body);
      ellipse(7,-25,krool?15:12,krool?19:15,krool?"#e7c156":"#f1dca6");
      ellipse(3,-47,yoshi?13:16,13,body);ellipse(17,-42,yoshi?16:13,9,yoshi?body:art.muzzle);
      ellipse(10,-52,5,7,"#f6eee0");ellipse(12,-52,2,4,"#222e35");ellipse(26,-44,2,1.5,"#283a32");
      if(yoshi) {
        ellipse(1,-54,5,8,"#fffcf0");eye(3,-54,2,4,"#415469");
        spot(21,-46,1.3,1.7,"#27592c");
      }
      if(bowser) {
        box(-12,-38,26,5,"#39333a");
        for(const x of [-9,0,9])poly([[x-2,-36],[x+2,-36],[x,-31]],"#fff2cb");
        for(const y of [-25,-18])box(-2,y,19,1,"#c3985c");
      }
      if (bowser || krool) {
        poly([[7,-60],[18,-58],[18,-55],[8,-56]],bowser?"#b9492c":"#456b36");
        for(const tooth of [12,19,25])poly([[tooth,-39],[tooth+3,-39],[tooth+1,-35]],"#fff4d9");
      }
      if(bowser) {poly([[-8,-56],[-14,-68],[-2,-59]],"#f2e9d6");poly([[10,-57],[15,-68],[17,-53]],"#f2e9d6");poly([[-10,-56],[-6,-67],[0,-59],[5,-65],[11,-56]],"#c44429");}
      if(krool)poly([[-7,-57],[-9,-67],[-2,-62],[4,-71],[10,-62],[16,-67],[15,-57]],"#e7c156");
      if(dragon) {poly([[-5,-56],[-12,-66],[1,-58]],body);poly([[9,-56],[15,-67],[17,-51]],body);}
      for(const side of [-1,1]) {ellipse(side*12-p.stride*side/2,-5-footLift(side),10*model.shoes,5,yoshi?boots:body);limb(side*15,-35,side*p.arm,body);}
      if(yoshi){ellipse(14,-55,4,6,"#fff8eb");ellipse(15,-54,1.8,4,"#27343b");ellipse(24,-43,2,1,"#3b7639");}
      if(name === "Ridley"){poly([[12,-53],[37,-46],[17,-40]],art.muzzle);poly([[-1,-52],[-16,-61],[-6,-41]],body);}
      if(name === "Charizard")poly([[-37,-19],[-45,-35],[-38,-30],[-34,-40],[-30,-25]],"#ffb139");
      ctx.restore();return;
    }
    if (art.rig === "quadruped") {
      for(const side of [-1,1]) for(const leg of [-16,12]) {
        ctx.save();ctx.translate(leg,-13);ctx.rotate(Math.sign(leg)*side*p.stride/16);
        box(-4,0,8,12,body);ellipse(2,12,6,3,accent);ctx.restore();
      }
      ellipse(-2,-22,24,13,body);ellipse(20,-30,14,12,body);
      ellipse(30,-26,9,6,accent);
      if(has("plant")) {poly([[-20,-28],[-33,-46],[-8,-37],[13,-49],[20,-28]],"#469957");ellipse(-2,-43,13,10,accent);poly([[-10,-46],[-5,-54],[1,-47],[8,-52],[9,-43]],accent);poly([[12,-37],[15,-46],[20,-39]],body);ellipse(-15,-20,4,3,"#428a80");}
      if(has("ears")) {ellipse(15,-32,5,12,"#613d2c");}
      if(has("bird")) {ellipse(-8,-18,6,5,"#70442e");ellipse(-4,-43,12,8,"#71513e");ellipse(3,-47,8,7,"#43915e");poly([[8,-47],[22,-44],[8,-40]],"#efc357");ellipse(7,-48,1.5,2,"#182333");}
      if(has("bird")) {
        ellipse(30,-25,9,6,"#f2dbba");ellipse(36,-28,4,3,"#202334");
        eye(-1,-44,1.8,2.6,"#765b37");
      }
      ellipse(25,-34,4.5,5,"#fffcef");eye(26,-34,2.7,4,has("plant")?"#d65569":"#774830");
      ctx.restore();return;
    }
    if (["Pikachu","Pichu","Squirtle","Sonic","Lucario","Greninja","Incineroar","Isabelle","Donkey Kong","Diddy Kong","Banjo & Kazooie"].includes(name)) {
      const mouse=art.rig === "mouse", sonic=name === "Sonic", ape=has("ape")||name === "Diddy Kong", squirtle=name === "Squirtle";
      if(squirtle) {ellipse(-9,-24,16,18,"#966d43");ellipse(-12,-25,12,14,"#bd934d");}
      if(has("tail")||mouse||name === "Banjo & Kazooie") {
        if(mouse)poly([[-8,-18],[-22,-24],[-17,-34],[-31,-42],[-37,-34],[-24,-29],[-28,-20],[-10,-11]],accent);
        else {ctx.strokeStyle=sonic?body:accent;ctx.lineWidth=5;ctx.beginPath();ctx.moveTo(-9,-16);ctx.bezierCurveTo(-25,-6,-34,-22,-24,-33);ctx.stroke();}
      }
      if(mouse && name==="Pikachu") {
        poly([[-18,-27],[-28,-31],[-23,-38],[-35,-43],[-41,-33],[-28,-29],[-31,-23],[-20,-19]],body);
      }
      if(sonic)for(let i=0;i<3;i++)poly([[-9,-51+i*9],[-29,-40+i*8],[-10,-34+i*8]],body);
      if(name === "Banjo & Kazooie") {box(-22,-37,13,25,"#315aac");ellipse(-18,-43,7,10,"#d94735");poly([[-21,-47],[-33,-43],[-21,-40]],"#efc956");}
      ellipse(0,-24,ape?19:mouse?17:13,ape?20:17,body);
      if(sonic||squirtle||name === "Lucario"||name === "Banjo & Kazooie")ellipse(5,-24,9,13,sonic?skin:squirtle?"#e9d3a5":name === "Lucario"?"#e0d2a1":skin);
      if(ape)ellipse(2,-21,12,15,skin);
      if(name === "Isabelle") {poly([[-11,-35],[11,-35],[14,-18],[-12,-18]],accent);box(-11,-17,24,8,"#76633e");}
      if(name === "Incineroar") {for(let i=0;i<3;i++)box(-13,-36+i*10,26,4,accent);poly([[-15,-15],[-18,-22],[-5,-19],[0,-25],[7,-19],[17,-23],[14,-14]],"#f7ac35");}
      ellipse(2,-46,mouse?17:ape?17:14,mouse?15:14,body);
      if(ape) {
        ellipse(-12,-46,5,6,skin);ellipse(5,-45,11,10,skin);ellipse(13,-39,10,6,skin);
        if(has("tie")) poly([[-10,-57],[-3,-66],[7,-60],[13,-54]],body);
        spot(15,-41,1,1,"#633925");spot(19,-41,1,1,"#633925");
      }
      else if(sonic) {ellipse(8,-40,12,7,skin);ellipse(14,-43,3,2,"#222a37");}
      else if(!mouse && !squirtle && name!=="Isabelle")ellipse(15,-41,9,6,art.muzzle);
      if(name==="Pichu") {
        for(const side of [-1,1]) {
          ctx.save();ctx.scale(side,1);
          poly([[3,-56],[13,-74],[24,-72],[23,-59],[13,-51]],"#342c35");
          poly([[7,-56],[15,-69],[19,-67],[17,-58],[12,-54]],body);
          ctx.restore();
        }
        poly([[-13,-34],[-6,-28],[-3,-32],[3,-25],[11,-33]],"#392f3c");
      }
      else if(mouse) {poly([[-10,-54],[-16,-75],[-2,-58]],body);poly([[7,-56],[17,-75],[18,-48]],body);poly([[-15,-70],[-16,-75],[-9,-68]],"#30333a");poly([[14,-69],[17,-75],[17,-64]],"#30333a");}
      else if(name === "Isabelle") {ellipse(-12,-42,6,14,body);ellipse(17,-42,6,14,body);ellipse(1,-61,8,8,body);box(-6,-60,13,3,"#d64242");}
      else if(sonic||name === "Lucario"||name === "Incineroar") {poly([[-11,-53],[-14,-67],[-3,-55]],body);poly([[7,-55],[14,-65],[15,-48]],body);}
      if(name === "Greninja") {poly([[-13,-50],[-28,-65],[-4,-56]],body);poly([[8,-53],[28,-61],[15,-43]],body);box(-10,-37,24,6,accent);poly([[-8,-35],[-30,-30],[-28,-23],[-6,-30]],accent);}
      if(squirtle) {
        for(const ex of [-3,11]) eye(ex,-48,3.3,5.7,"#ae5e40");
        poly([[-2,-40],[11,-41],[6,-36]],"#cc6563");
        for(const y of [-27,-21])box(-2,y,15,1,"#b38f58");
      } else if(mouse) {
        for(const ex of [-5,10]) eye(ex,-48,3,3.8,"#674436");
        for(const ex of [-11,15])spot(ex,-40,4,3.5,name==="Pichu"?"#fd94ad":"#e53733");
        spot(3,-44,1.5,1,"#211f28");
        ctx.beginPath();ctx.moveTo(-1,-41);ctx.quadraticCurveTo(1,-39,3,-41);ctx.quadraticCurveTo(5,-39,7,-41);ctx.stroke();
      } else if(sonic) {
        for(const ex of [1,10]) {ellipse(ex,-50,5,8,"#fff8e8");eye(ex+1,-49,2,5,"#36895c");}
        spot(16,-43,3,2,"#182332");
      } else if(ape) {
        for(const ex of [2,10]) {ellipse(ex,-48,4,5,"#fffaf0");eye(ex+1,-48,1.9,3,"#583124");}
        if(has("tie"))poly([[-4,-55],[6,-52],[14,-55],[8,-50],[4,-50]],body);
      } else if(name==="Isabelle") {
        ellipse(3,-40,8,5,"#fff2d8");
        for(const ex of [-3,9])eye(ex,-48,1.9,3,"#5c3830");
        spot(3,-43,2.5,1.5,"#523529");
        box(-4,-35,9,4,"#bf4337");
      } else eye(7,-48,2.5,4,"#51404a");
      if(name === "Lucario"){poly([[-7,-49],[10,-54],[14,-48],[-2,-43]],"#273243");ellipse(10,-49,2,2,"#df6570");}
      if(name === "Incineroar"){poly([[-11,-53],[6,-52],[10,-46],[-7,-46]],accent);ellipse(8,-48,3,2,"#91b847");}

      if(name === "Banjo & Kazooie"){ellipse(-6,-57,5,5,body);ellipse(12,-58,5,5,body);ellipse(18,-42,4,3,"#30353d");}

      if(has("tie")) {
        poly([[-3,-34],[7,-34],[5,-30],[8,-16],[1,-12],[-5,-16],[0,-30]],accent);
        ctx.fillStyle="#ffdf42";ctx.font="bold 6px sans-serif";ctx.fillText("DK",-3,-17);
      }
      if(name === "Diddy Kong") {ellipse(0,-59,14,5,accent);box(0,-60,23,3,accent);box(-12,-31,24,16,accent);poly([[0,-29],[2,-24],[7,-23],[3,-20],[4,-15],[0,-18],[-4,-15],[-3,-20],[-7,-23],[-2,-24]],"#f9d15d");}
      for(const side of [-1,1]) {ellipse(side*9-side*p.stride/2,-4-footLift(side),(mouse||ape?9:8)*model.shoes,4*model.shoes,mouse||squirtle||ape?body:boots);limb(side*(ape?18:13),-32,side*p.arm,body,sonic);}
      if(sonic)for(const side of [-1,1])box(side*9-6,-5,12,2,"#f4eee4");
      if(name === "Lucario")poly([[0,-29],[5,-34],[6,-25]],"#e9e5d9");
      ctx.restore();return;
    }
    if (art.rig === "plant") {
      poly([[-18,-18],[-13,-2],[13,-2],[18,-18]],"#be7148");box(-20,-23,40,7,"#e39562");
      const bend=p.attack ? p.swing*12 : Math.sin((f.frame||0)*0.1)*3;
      ctx.strokeStyle=body;ctx.lineWidth=8;ctx.beginPath();ctx.moveTo(0,-22);ctx.quadraticCurveTo(bend,-38,bend,-49);ctx.stroke();
      ellipse(bend,-49,20,16,accent);ellipse(bend+10,-47,12,10,"#f4eee1");
      poly([[bend+1,-51],[bend+20,-48],[bend+3,-43]],"#3f2732");
      ellipse(bend-8,-55,4,4,"#f4eee1");ellipse(bend-13,-45,3,3,"#f4eee1");
      poly([[0,-30],[-20,-39],[-13,-25]],body);poly([[0,-32],[20,-38],[13,-26]],body);
      ctx.restore();return;
    }
    if (art.rig === "robot") {
      box(-23,-8,46,8,accent);box(-8,-35,16,28,body);box(-20,-57,40,19,body);
      box(-15,-53,30,10,"#252b38");ellipse(-8,-48,5,4,"#e45449");ellipse(8,-48,5,4,"#e45449");
      ellipse(-9,-49,1.5,1.5,'#ffe3c5');ellipse(7,-49,1.5,1.5,'#ffe3c5');
      box(-4,-34,8,4,'#b5bbc0');box(-4,-24,8,4,'#b5bbc0');box(-16,-7,32,2,'#f0eadb');
      limb(-18,-34,-p.arm,body);limb(18,-34,p.arm,body);
      ctx.restore();return;
    }
    if (has("backpack")) box(-17,-37,12,24,"#b78340");
    if (has("cape") || has("robe") || has("coat")) poly([[-9,-39],[-22-Math.abs(p.stride),-5-Math.abs(p.lift)],[13-Math.abs(p.stride),-6],[8,-37]],has("coat")?body:accent);
    if(name === "Sephiroth") {poly([[-8,-40],[-15,-62],[-39,-54],[-51,-28],[-24,-34],[-18,-14]],"#191b27");for(let i=0;i<5;i++)poly([[-23-i*4,-42+i*3],[-45-i*2,-22+i*6],[-28-i*3,-27+i*5]],"#242633");}
    if ((has("wings") || has("wing")) && name !== "Sephiroth") {
      poly([[-6,-30],[-37,-52],[-27,-17],[-9,-11]], has("dinosaur") ? accent : "#e6e7ef");
      if (has("wings")) poly([[6,-30],[29,-47],[25,-18],[10,-11]], has("dinosaur") ? accent : "#e6e7ef");
    }
    if (has("shell")) ellipse(-10,-23,17,20,accent);
    if (has("backpack")) box(-19,-32,12,23,name === "Banjo & Kazooie" ? "#315aac" : accent);
    if (name === "Banjo & Kazooie") {ellipse(-17,-43,7,10,"#d94735");poly([[-20,-47],[-32,-43],[-20,-40]],"#efc956");}
    if (has("bear")) {ellipse(-9,-53,5,5,body);ellipse(10,-53,5,5,body);}
    if (has("tail")) poly([[-6,-9],[-29,-17],[-32,-34],[-24,-26],[-18,-17]],accent);
    if (has("lightning")) poly([[-8,-11],[-23,-19],[-17,-26],[-30,-36],[-38,-29],[-24,-22],[-30,-15],[-12,-5]],accent);
    if (has("spines") || has("spikes")) for (let i=0;i<3;i++) poly([[-10,-36+i*10],[-28,-29+i*10],[-10,-22+i*10]],body);
    if (has("flame")) poly([[-26,-12],[-34,-30],[-27,-25],[-24,-40],[-18,-23],[-17,-13]],"#ffac35");
    const round = has("round") || has("pac") || has("mouse") || has("turtle");
    for (const side of [-1,1]) {
      const lift = footLift(side);
      if (round) {
        ellipse(side*(9-p.stride/2),-5*model.shoes-lift,10*model.shoes,5*model.shoes,accent);
        continue;
      }
      // Carry the shoe through both joints so it follows the shin throughout the step.
      const thigh = side*p.stride/16 - lift/13;
      const knee = lift/7;
      ctx.save();
      ctx.translate(side*6,-5*model.shoes-17*model.legs);
      ctx.rotate(thigh);
      box(-4,0,8,9*model.legs,art.pants);
      ctx.translate(0,8*model.legs);
      ctx.rotate(knee);
      box(-3.5,0,7,9*model.legs,art.pants);
      ctx.translate(0,9*model.legs);
      ctx.rotate(-thigh-knee+lift/18);
      ellipse(2,0,7*model.shoes,5*model.shoes,boots);
      ctx.restore();
    }
    if (has("dress")) poly([[-7,-34],[-21,-4],[22,-4],[8,-34]],body);
    else if (has("block")) box(-11,-35,22,22,body);
    else if (art.rig === "human") poly([[-11*model.shoulders,-38],[11*model.shoulders,-38],[9,-17],[-9,-17]],body);
    else ellipse(0,-24,has("ape") ? 19 : round ? 21 : 13,round ? 21 : 17,body);
    if (has("belly") || has("dinosaur") || has("turtle")) ellipse(5,-21,10,13,"#eee2b1");
    if (has("overalls")) { box(-10,-28,20,15,accent); box(-9,-36,5,18,accent); box(5,-36,5,18,accent); ellipse(-6,-24,2,2,"#f8d14c"); ellipse(7,-24,2,2,"#f8d14c"); }
    if (has("stripes")) { box(-11,-31,22,4,accent); box(-11,-23,22,4,accent); }
    if (has("jacket") || has("gi") || has("coat")) poly([[-10,-37],[1,-20],[10,-37],[9,-14],[-9,-14]],body);
    if (has("tie")) poly([[1,-34],[6,-31],[7,-15],[1,-11],[-3,-17]],accent);
    if (has("clown")) {ellipse(0,-13,25,16,"#eeeeda");ellipse(0,-26,25,4,accent);ellipse(-8,-14,4,5,"#292e36");ellipse(8,-14,4,5,"#292e36");ellipse(0,-5,8,3,"#e54c48");ellipse(-20,-2,7,4,accent);ellipse(20,-2,7,4,accent);}
    if (has("robot")) { box(-17,-32,34,13,body); box(-6,-20,12,14,accent); box(-22,-5,44,7,body); }
    if (has("pot")) { poly([[-16,-17],[-12,-2],[12,-2],[16,-17]],"#bd6b42"); box(-18,-20,36,6,"#df8351"); box(-3,-40,6,20,body); }
    if (has("quadruped")) ellipse(-10,-18,22,11,body);
    if (has("plant")) { poly([[-12,-30],[-30,-47],[-3,-39],[14,-53],[20,-30]],"#4b9b57"); ellipse(0,-40,12,12,accent); }
    limb(-12*model.shoulders,-33,-p.arm,body,has("gloves"));
    ctx.save(); ctx.translate(12*model.shoulders,-33); ctx.rotate(p.arm);
    limb(0,0,0,body,has("gloves") || has("boxer"));
    ctx.translate(0,9);ctx.rotate(p.attack ? -0.6 + p.swing*0.7 : -0.2);
    if (has("sword") || has("buster") || has("key")) {
      // Point the blade away from the forearm and pivot at the grip.
      ctx.save();ctx.translate(0,10);ctx.rotate(0.94+p.swing*(p.attack ? 2.25 : 0));ctx.translate(0,-10);
      const length = name === "Sephiroth" ? 65 : has("buster") ? 48 : 32;
      const blade = name === "Pyra" ? "#ef554c" : name === "Mythra" ? "#f3dc84" : "#c9d5df";
      poly([[1,10],[has("buster") ? 13 : 5,10],[5,-length],[0,-length-5]],blade);
      box(-5,9,19,4,accent);
      if (has("ring")) {box(0,-length,7,length+10,"#d94449");ellipse(4,-12,7,7,"#e75258");ellipse(4,-12,3,3,"#58cde2");}
      if (has("key")) box(5,-length,12,7,"#efcc62");
      if (has("buster")) {spot(4,4,2,2,"#416774");spot(9,4,2,2,"#416774");}
      else if (!has("ring")) {
        poly([[-6,7],[2,10],[11,7],[8,13],[-4,13]],"#e8bc56");
        spot(2,10,2,2,body);
      }
      ctx.restore();
    }
    if (has("hammer")) { ctx.save();ctx.translate(0,10);ctx.rotate(1.05);ctx.translate(0,-10); box(0,-18,5,34,"#aa7541"); box(-10,-30,26,18,"#ad723e");box(-9,-30,4,18,accent);box(11,-30,4,18,accent);ctx.restore(); }
    if (has("cannon") || has("blaster")) box(-3,5,has("cannon") ? 24 : 18,has("cannon") ? 12 : 7,accent);

    if (has("staff")) { ctx.save();ctx.translate(0,10);ctx.rotate(0.68);ctx.translate(0,-10);box(0,-50,4,65,"#dbbd55"); ellipse(2,-50,7,9,"#65d8d6");ctx.restore(); }
    if (has("bow")) { ctx.beginPath(); ctx.arc(5,0,22,-1.4,1.4); ctx.strokeStyle=accent; ctx.lineWidth=4; ctx.stroke(); }
    if (has("whip")) {ctx.strokeStyle="#b7bac1";ctx.lineWidth=2;ctx.beginPath();ctx.moveTo(3,10);ctx.quadraticCurveTo(35,5,45,26);ctx.stroke();}
    if (has("coils")) {for(let i=0;i<8;i++)ellipse(7+i*4,11+Math.sin(i)*2,4,3,"#d4b554");ellipse(41,12,9,7,"#de7440");}
    if (has("pickaxe")) { box(0,-17,4,32,accent); box(-12,-20,27,6,"#a6d8da"); }
    if (has("book")) box(-6,8,13,17,accent);
    ctx.restore();
    ctx.save();ctx.translate(0,-46);ctx.scale(model.head,model.head);ctx.translate(0,46);
    if (!round || has("mouse")) {
      if (has("block")) box(-12,-57,24,23,skin);
      else ellipse(1,-46,art.rig === "human" ? 9 : 12,art.rig === "human" ? 10 : 13,has("animal") || has("dinosaur") || has("mouse") || has("bird") ? body : skin);
    }
    if (has("snout") || has("dinosaur") || has("ape") || has("frog") || has("bear")) ellipse(12,-39,12,8,has("ape") || has("bear") ? skin : body);
    if (has("bird")) poly([[8,-44],[23,-39],[8,-34]],"#efc357");
    if (has("ears")) {
      poly([[-11,-44],[-18,has("mouse") ? -76 : -64],[-3,-53]],body);
      poly([[6,-52],[15,has("mouse") ? -76 : -64],[17,-44]],accent);
    }
    if (has("jacket") && (has("animal") || has("bird"))) {
      poly([[-11,-37],[12,-37],[8,-31],[2,-25],[-3,-32]],name==="Wolf"?"#995ad3":"#dc3632");
      box(-11,-20,22,4,"#343647");box(-2,-20,6,4,"#d3ccae");
      if(has("animal")) {
        poly([[-10,-53],[-15,-60],[-8,-56]],"#f3c4b3");
        poly([[8,-54],[13,-60],[13,-54]],"#f3c4b3");
      }
      box(-12,-49,6,11,"#626b79");spot(-9,-45,2,3,"#8be3ee");
    }
    if (has("pointed_ears")) poly([[-6,-48],[-17,-52],[-10,-41],[-6,-42]],skin);
    if (has("cap") && has("pointed_ears")) {
      poly([[10,-54],[1,-61],[-13,-58],[-23,-34],[-8,-44]],body);
      poly([[-12,-55],[-12,-39],[-6,-45],[-5,-52],[2,-48],[5,-54],[12,-48],[11,-56]],art.hair);
    } else if (has("spiky") && name !== "Lucas") {
      poly([[-9,-42],[-19,-58],[-9,-55],[-11,-68],[-2,-61],[5,-72],[7,-60],[19,-65],[12,-54],[17,-54],[9,-46],[4,-54],[0,-47],[-4,-53]],art.hair);
    } else if (name === "Lucas") {
      poly([[-11,-46],[-15,-56],[-6,-55],[-9,-61],[4,-59],[9,-66],[14,-58],[10,-52],[-5,-51]],art.hair);
    } else if (["Marth","Lucina","Ike","Link","Sephiroth","Byleth","Hero"].includes(name)) {
      const hair = art.hair;
      ellipse(-2,-54,13,6,hair);poly([[-13,-54],[-15,-36],[-8,-40],[-5,-53],[3,-44],[8,-52],[13,-45],[11,-57]],hair);
      if(["Lucina","Sephiroth","Byleth","Hero"].includes(name)) box(-15,-52,8,name === "Sephiroth"?42:28,hair);
    } else if (has("hair")) {
      ellipse(0,-54,11,6,art.hair);
      poly([[-11,-54],[-10,-41],[-6,-49],[-3,-53],[2,-48],[6,-52],[11,-48],[10,-56]],art.hair);
      if (has("dress") || has("long_hair"))
        poly([[-10,-55],[-15,-44],[-14,-35],[-21,-24],[-11,-27],[-5,-35],[-8,-47]],art.hair);
    }
    if (has("moustache") || has("beard") || name==="Ness") {
      ellipse(-7,-44,4,5,skin);
      poly([[-10,-44],[-12,-54],[7,-54],[-5,-49],[-5,-43]],art.hair);
    }
    if (has("tentacles")) { ellipse(0,-53,16,8,accent); box(-18,-53,7,31,accent); box(11,-53,7,28,accent); }
    if (has("ponytail")) poly([[-8,-55],[-22,-57],[-19,-27],[-11,-37]],art.hair);
    if (has("hood")) {
      ellipse(0,-46,16,16,body);ellipse(2,-46,14,14,"#fff4dc");ellipse(3,-46,10,10,skin);
      poly([[-6,-50],[-3,-55],[6,-55],[11,-50],[3,-52],[-2,-48]],"#754633");
      box(-12,-22,24,4,"#eee4d1");
    }
    if (has("helmet") || (has("armor") && has("visor"))) { ellipse(0,-44,15,15,body); ellipse(4,-43,10,9,has("visor") ? "#7bdfbb" : skin); }
    if (has("cap") && !has("pointed_ears") && !has("coils")) {
      ellipse(0,round ? -42 : -55,14,7,has("overalls") ? body : accent);
      box(-5,round ? -44 : -55,24,4,has("overalls") ? body : accent);
      if (has("overalls")) {
        ellipse(5,-57,5,5,"#f3f0e5"); ctx.fillStyle=body; ctx.font="bold 7px sans-serif";
        ctx.fillText(name === "Luigi" ? "L" : name === "Wario" ? "W" : "M",2,-54);
      }
    }
    if (has("crown")) {
      const circlet=name==="Zelda" || name==="Palutena";
      if(circlet) poly([[-12,-55],[0,-53],[12,-55],[0,-49]],"#ffd668");
      else poly([[-7,-57],[-10,-65],[-4,-62],[0,-69],[4,-62],[10,-65],[7,-57]],"#f3cd55");
      ellipse(0,circlet?-53:-61,2,2.5,name==="Daisy"?"#28bcad":"#db4558");
    }
    if (has("horns") && name !== "Corrin") { poly([[-11,-51],[-16,-66],[-4,-54]],"#ece4d5"); poly([[8,-54],[15,-65],[14,-49]],"#ece4d5"); }
    if (has("tuft")) ellipse(0,round ? -48 : -61,5,8,accent);
    if (has("antenna")) { box(-1,-71,2,16,accent); ellipse(0,-73,4,4,accent); }
    if (has("headband") || has("scarf")) { box(-12,-49,25,4,accent); poly([[-10,-47],[-25,-42],[-23,-34],[-8,-43]],accent); }
    if (has("coils")) box(-9,-47,21,5,"#d78d35");
    if (name==="Joker") poly([[-10,-50],[1,-49],[13,-52],[8,-42],[1,-45],[-6,-41]],"#fcfcff");
    else if (has("mask") || has("goggles")) box(-9,round ? -30 : -47,22,8,has("mask") ? accent : "#303546");
    if(has("glasses")) {ctx.strokeStyle="#25222e";ctx.lineWidth=1;ctx.strokeRect(-5,-49,8,5);ctx.strokeRect(5,-49,8,5);box(3,-48,2,1,"#25222e");}
    const eyeY = round && !has("mouse") ? -28 : -45;
    if (has("hood") || name==="Ness" || name==="Lucas" || name==="Villager") {
      for (const ex of [-2,7]) spot(ex,-45,1.6,3,"#282035");
      spot(3,-40,1.6,1,"#b25846");
      if (name==="Villager") poly([[0,-42],[3,-46],[6,-42]],"#d65736");
    } else if (!has("visor") && !has("flat")) {
      const eyes = art.colors.eyes || "#27344b";
      for (const ex of has("bird") || has("animal") ? [6] : [-2,6]) {
        const w=has("moustache") ? 3.3 : 2.7;
        spot(ex,eyeY,w,3.8,"#fffaf3");
        eye(ex+0.6,eyeY,1.55,2.9,eyes);
        if (has("fighting_stance") || has("sword") || has("moustache") || has("animal"))
          poly([[ex-3,eyeY-5],[ex+3,eyeY-3],[ex+3,eyeY-4.5],[ex-3,eyeY-6]],art.hair);
      }
      if (!has("moustache") && !has("beard")) spot(4,eyeY+6,2.1,0.65,"#934b48");
    }
    if (has("moustache")) {
      for(let i=0;i<5;i++)spot(-2+3*i,-40+Math.sin(i*Math.PI/4)*1.8,3.2,2.4,"#30202a");
      ellipse(9,-42,5.4,4.6,name==="Wario"?"#eb8d84":skin);
      spot(10,-44,2,1,"#ffdebe");
    }
    if (has("beard")) poly([[-7,-45],[-2,-40],[8,-41],[7,-36],[-2,-35]],art.hair);
    if (has("muzzle") && !has("bird")) {ellipse(10,-40,8,5,art.muzzle);ellipse(15,-42,2.5,2,"#263240");}
    if (name === 'Lucina') {box(-9,-57,17,2,'#d1b778');poly([[-4,-56],[0,-54],[3,-56]],'#a3b5d8');}
    if (name === 'Sephiroth') {poly([[-9,-56],[-14,-53],[-17,-7],[-12,-13],[-7,-45]],art.hair);}
    if (name === 'Fox' || name === 'Wolf') {poly([[-9,-48],[-17,-44],[-12,-36],[-6,-39]],art.body);}
    if (name === 'Falco') {poly([[-10,-53],[-14,-65],[-2,-58],[6,-62],[11,-53]],art.body);}
    if (name === 'Wario') {poly([[-4,-40],[0,-45],[4,-40],[8,-44],[13,-39]],'#513b29');}
    if (name === 'Corrin') {poly([[-10,-55],[-16,-63],[-12,-47]],'#b2acb6');}
    if (name === 'Bayonetta') {poly([[-13,-24],[-21,-8],[-15,-5],[-10,-20]],'#a84b59');}
    if (name === 'Kazuya') {poly([[-8,-58],[-15,-62],[-12,-47],[-7,-45]],art.hair);}
    if (name === 'Sora') {poly([[-9,-37],[-4,-29],[1,-35],[7,-28],[10,-37]],'#f3eee0');}


    if (name==="Wolf") {
      poly([[-7,-48],[0,-49],[1,-43],[-5,-42]],"#222335");
      poly([[-9,-51],[1,-49],[9,-55],[1,-47]],"#292833");
    }
    if (name==="Ganondorf") {
      poly([[-11,-47],[-9,-40],[4,-34],[9,-40],[2,-38],[-6,-42]],art.hair);
      ellipse(0,-54,4,5,"#e1b144");spot(0,-54,2.5,3,"#c93934");
    }
    if (name==="Captain Falcon") {
      ellipse(0,-47,14,14,"#c73236");
      poly([[-11,-51],[11,-51],[13,-44],[0,-41],[-10,-45]],"#243048");
      poly([[-11,-58],[1,-54],[12,-59],[6,-51],[2,-47],[-1,-52]],"#f6cd49");
      poly([[-3,-41],[11,-43],[8,-35],[1,-35]],skin);
    }
    if (has("doctor")) ellipse(0,-58,5,5,"#a5c6d4");
    ctx.restore();
    if (has("bow")) {
      poly([[-10,-36],[9,-36],[-5,-21],[-10,-24],[1,-33]],"#c4984c");
      box(-11,-20,22,4,"#72523b");
      for(const x of [-11,-8,-5])ellipse(x,-53-(x+11)*0.6,2,3,"#e7bd50");
    }
    if (has("jewel") || has("flower") || has("stars") || has("pocket")) ellipse(2,-24,4,4,accent);
    if(has("dress")) {poly([[-6,-33],[6,-33],[17,-5],[-17,-5]],name === "Zelda"?"#f4eddb":body);box(-8,-31,16,3,"#d9bc55");}
    if(has("dress")) {
      poly([[-8,-36],[0,-30],[8,-36],[4,-37],[0,-34],[-4,-37]],"#fff2da");
      ellipse(0,-30,3,4,"#edbb4a");spot(0,-30,2,3,"#28a7b8");
      poly([[-17,-6],[0,-10],[17,-6],[16,-4],[-16,-4]],"#fff2da");
    }
    if(["Marth","Lucina","Roy","Chrom","Ike","Link","Young Link","Toon Link","Hero","Byleth","Pyra","Mythra","Corrin"].includes(name)) {
      box(-10,-36,20,3,"#d5bc69");box(-10,-19,20,3,"#73513d");ellipse(0,-18,2,2,"#e4c573");
      if(has("armor")) {ellipse(-12,-35,5,4,body);ellipse(12,-35,5,4,body);box(-8,-32,16,9,"#c7cbd1");}
    }
    if(name === "Link") {poly([[-10,-36],[8,-20],[9,-24],[-7,-38]],"#775438");box(-5,-29,10,2,"#f1edda");}
    if(name === "Ness" || name === "Lucas") {box(-11,-32,22,4,accent);box(-11,-24,22,4,accent);}
    if(name === "Villager") {ctx.fillStyle="#f5eee1";ctx.font="bold 11px sans-serif";ctx.fillText("1",-3,-23);}
    if(name === "Sheik") {box(-9,-45,20,6,"#e8dfc9");poly([[-6,-33],[0,-28],[6,-33],[0,-20]],"#c44149");box(-10,-17,20,3,"#b8b5ae");}
    if(name === "Joker") {box(-12,-31,4,21,"#303140");box(7,-31,4,21,"#303140");}
    if(name === "Captain Falcon") {box(-12,-17,24,3,"#c5873a");}
    if(name === "Little Mac") {box(-11,-19,22,5,"#f2f0df");box(-7,-17,14,4,accent);}
    if(name === "Ryu" || name === "Ken") {box(-12,-17,24,3,"#2e2c32");poly([[-9,-37],[1,-25],[8,-37],[4,-33],[1,-29],[-5,-33]],skin);}
    if(name === "Kazuya") {poly([[-10,-38],[10,-38],[8,-19],[-8,-19]],skin);box(-11,-17,22,3,"#ad343b");box(6,-13,3,9,"#ad343b");}
    if(name === "Terry") {poly([[-9,-36],[9,-36],[7,-18],[-7,-18]],"#f1eee4");box(-12,-35,5,19,body);box(8,-35,5,19,body);}
    if(name === "Bayonetta") {ctx.strokeStyle="#d7d5db";ctx.lineWidth=1;ctx.beginPath();ctx.moveTo(-8,-31);ctx.lineTo(7,-20);ctx.lineTo(-7,-16);ctx.stroke();}
    if(name === "Inkling") {box(-10,-25,20,6,"#282c33");ellipse(7,-46,4,6,"#eceee5");ellipse(8,-46,2,4,"#212b34");}
    if (name === "Min Min") {box(-12,-30,24,4,"#e8c264");ellipse(-2,-60,16,5,"#da783d");poly([[-17,-60],[-9,-70],[10,-70],[15,-59]],body);}
    if(name === "Olimar") {ctx.strokeStyle="rgba(200,232,247,0.8)";ctx.lineWidth=1.5;ctx.beginPath();ctx.ellipse(0,-47,19,22,0,0,Math.PI*2);ctx.stroke();ellipse(0,-73,3,3,"#eb593f");}
    if(name === "Sora") box(-10,-30,20,3,"#f4eed6");
    if(name === "Pyra" || name === "Mythra") {ellipse(0,-29,3,4,"#68e4c6");box(-10,-21,20,2,"#cfb358");}
    if (has("star")) {poly([[27,-37],[30,-44],[33,-37],[40,-36],[35,-31],[36,-24],[30,-28],[24,-24],[25,-31],[20,-36]],accent);ellipse(28,-34,1,2,"#27323d");ellipse(33,-34,1,2,"#27323d");}
    if (has("pac")) poly([[5,-26],[23,-36],[23,-16]],"#202534");
    ctx.restore();
  }
  return {drawFighter};
})();
if (typeof module !== "undefined") module.exports = BattleFighters;
