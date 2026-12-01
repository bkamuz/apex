import { createPlacementTool } from '../tools/placementTool';
import type { ToolIcon } from '../tools/icons';
import type { ToolTab } from '../tools/Tool';
import { ApexTabs } from '../tools/tabs';
import type { Plugin } from './types';

/** A create-tool plugin that places one already-registered component. */
export function componentPlugin(
  componentId: string,
  options: { tab?: ToolTab; icon?: ToolIcon } = {},
): Plugin {
  const tab = options.tab ?? ApexTabs.building;
  return {
    id: componentId,
    descriptor: { purpose: `Placement tool for ${componentId}.` },
    install(host) {
      const definition = host.component(componentId);
      if (!definition) return;
      host.registerTool(createPlacementTool(definition, { tab, icon: options.icon }));
    },
  };
}
