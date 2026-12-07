import type { ControllerStatusDto } from "@slidedeck/shared-types";
import type { IRemoteClientService } from "./RemoteClientService.js";

export interface IVolumeNavigationService {
  toggle(enabled: boolean): Promise<ControllerStatusDto>;
}

export class VolumeNavigationService implements IVolumeNavigationService {
  constructor(private readonly client: IRemoteClientService) {}

  toggle(enabled: boolean): Promise<ControllerStatusDto> {
    return this.client.setVolumeNavEnabled(enabled);
  }
}
