import {Config} from '@remotion/cli/config';

Config.setEntryPoint('./src/index.ts');
Config.setVideoImageFormat('png'); // JPEG frames would smear hard pixel edges
Config.setOverwriteOutput(true);
