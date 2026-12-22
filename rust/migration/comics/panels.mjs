import {p,capture} from './capture.mjs';
import {crops,cropControl,sizes,sizeControl,plates,plateControl} from './art.mjs';

capture('crops',crops(),cropControl);
capture('sizes',sizes(),sizeControl);
capture('plates',plates(p),plateControl);
