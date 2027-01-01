// Conversations inventées. j = il y a combien de jours, h = heure.
// Chaque message : [qui, texte, minutes après le précédent, options]. 1 = moi, 0 = l'autre.
const J=(j,h)=>{const d=new Date();d.setDate(d.getDate()-j);const[a,b]=h.split(":");d.setHours(a,b,0,0);return d};
const C=[
{id:"camille",n:"Camille Roux",fond:"aurore",epingle:1,tel:"06 39 98 04 12",mail:"camille@example.com",ne:"1997-05-14",s:[
 [J(2,"18:12"),[[0,"Tu as pu passer à la poste ?"],[1,"Non, c’était fermé",6],[1,"J’y retourne demain",0],[0,"Ok",2],[0,"Il faut la pièce d’identité",0],[0,"Et l’avis de passage",0]]],
 [J(1,"12:40"),[[1,"C’est bon je l’ai"],[0,"Super",3],[0,"Il est lourd ?",0,{mod:["Il est lour ?"]}],[1,"Ça va",1,{re:"haha",par:0}],[1,"Je le pose dans l’entrée",0],[1,"",1,{voix:4}],[0,"Merci",9]]],
 [J(0,"09:04"),[[0,"Tu rentres à quelle heure ce soir ?"],[0,"Je fais des lasagnes",0],[1,"Vers 19 h",4],[1,"Je prends du pain",0,{lu:1,re:"😍",par:0,mod:["Je prends du vin","Je prends du pin"]}],[0,"Parfait",12]]]]},
{id:"raclette",n:"Raclette 🧀",emo:"🧀",membres:["Camille Roux","Hugo Bernard","Inès Garnier"],s:[
 [J(1,"18:40"),[[0,"Qui a l’appareil ?",0,{de:1}],[1,"Moi, il est à la cave",2],[0,"Il marche encore ?",1,{de:1,rep:1}],[1,"Oui, testé dimanche",3,{re:"coeur",par:1}],[0,"Je prends les pommes de terre",5,{de:0}],[0,"Et la salade",0,{de:0}]]],
 [J(0,"08:12"),[[0,"On dit 19 h 30 ?",0,{de:2}],[1,"Parfait",4]]]]},
{id:"jules",n:"Jules Morel",tel:"06 39 98 33 47",mail:"jules@example.com",s:[
 [J(1,"10:02"),[[0,"Alors, ce permis ?"],[1,"Je l’ai",6,{effet:"claque"}],[0,"NON",0,{effet:"fort"}],[1,"Si si",1,{effet:"doux"}],[0,"Bravo !",0,{effet:"confettis"}],[0,"Tu le mérites",1,{effet:"projecteur"}],[1,"Merci",2,{effet:"coeur"}],[0,"On fête ça samedi ?",0,{effet:"ballons"}]]],
 [J(0,"07:58"),[[1,"Surprise samedi : Jo vient aussi",0,{effet:"encre"}],[0,"Trop bien",2,{effet:"echo"}],[1,"Et il apporte les platines",1,{effet:"lasers"}],[0,"Voilà",3,{effet:"fete"}],[1,"Bonne année",0,{effet:"artifice"}]]]]},
{id:"papa",n:"Papa",nl:1,tel:"06 39 98 27 50",s:[[J(1,"20:31"),[[0,"Appelle-moi quand tu peux, rien d’urgent"]]]]},
{id:"hugo",n:"Hugo Bernard",tel:"06 39 98 61 33",s:[[J(9,"19:22"),[[1,"",0,{lien:{t:"Librairie du port",d:"librairie.example",c:"#c8642f"}}],[1,"Ils en ont encore deux",0],[1,"Dépêche-toi",1,{lu:1}]]],[J(6,"11:05"),[[0,"La suite sort au printemps",0],[0,"",0,{lien:{t:"Marée haute, tome 2",d:"editions.example",c:"#6f93ab",p:"#5b7c93",img:"eau"}}]]],[J(2,"16:48"),[[1,"Je te rends ton livre lundi"],[0,"Pas de souci, prends ton temps",2],[0,"Tu en es où ?",0],[1,"Chapitre 12",11],[0,"Attends la fin du 13",1],[0,"Non en fait je dis rien",0,{del:1}],[1,"Trop tard",1],[0,"😂",0]]]]},
{id:"ines",n:"Inès Garnier",nl:1,fond:"couleur",tel:"06 39 98 15 78",s:[[J(9,"21:06"),[[1,"Regarde le ciel de ce soir",0],[1,"",0,{photo:"ciel"}],[0,"Magnifique",3]]],[J(3,"10:12"),[[0,"On se retrouve devant le ciné à 20 h ?"],[1,"Oui, je prends les places",5],[0,"Je te rembourse sur place",1],[1,"Laisse, tu as payé la dernière fois",2,{lu:1}]]]]},
{id:"num",n:"+33 6 00 00 00 00",num:1,s:[[J(5,"08:55"),[[0,"Bonjour, je passe relever le compteur mardi entre 9 h et 11 h. Merci de laisser l’accès libre."],[1,"Bonjour, c’est noté",40]]]]},
{id:"colis",n:"Livraison",num:1,sms:1,nl:1,s:[[J(8,"14:02"),[[0,"Votre colis arrive aujourd’hui entre 15 h et 17 h. Répondez 1 pour changer de jour."],[1,"1",3],[0,"C’est noté. Nouvelle livraison demain matin.",0]]]]},
{id:"lea",n:"Léa Martin",fond:"ciel",tel:"06 39 98 72 09",s:[[J(11,"21:15"),[[0,"Bien rentrée"],[1,"Top, bonne nuit",1]]]]},
{id:"yanis",n:"Yanis Lefèvre",fond:"eau",tel:"06 39 98 40 66",s:[[J(16,"13:20"),[[1,"Tu as encore la perceuse ?"],[0,"Oui, passe quand tu veux",25]]]]},
{id:"dentiste",n:"Cabinet dentaire",num:1,sms:1,s:[[J(23,"09:00"),[[0,"Rappel : rendez-vous demain à 10 h 30."]]]]},
{id:"maud",n:"Maud Perrin",s:[[J(31,"17:44"),[[0,"Merci pour samedi, c’était chouette"],[1,"On remet ça vite",8]]]]},
{id:"theo",n:"Théo Blanc",s:[[J(40,"19:02"),[[0,"Match reporté à dimanche"],[1,"Ok je préviens les autres",3]]]]}];
for(const c of C)c.m=c.s.flatMap(([d,l])=>{let t=+d;return l.map(([me,x,min=0,o],i)=>({me,t:x,d:new Date(t+=min*6e4),tete:!i,...o}))});
