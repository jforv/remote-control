import type { ControllerStatusDto, RadialTool } from "@slidedeck/shared-types";
import type { IRemoteClientService } from "./RemoteClientService.js";

export interface IFabToolController {
  selectTool(tool: RadialTool): Promise<ControllerStatusDto>;
}

export class FabToolControllerService implements IFabToolController {
  constructor(private readonly client: IRemoteClientService) {}

  selectTool(tool: RadialTool): Promise<ControllerStatusDto> {
    return this.client.selectRadialTool(tool);
  }
}
